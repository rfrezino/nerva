-- A blueprint is a package flagged at first publish (ARCHITECTURE.md + BLUEPRINT.json); the flag cannot change between versions.
alter table registry.packages add column if not exists blueprint boolean not null default false;

create or replace function registry.publish(token text, kind text, h text, n text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; b jsonb := registry.obj(body); ver text := registry.str(b, 'version'); descr text := coalesce(b ->> 'description', '');
        files jsonb := b -> 'files'; meta jsonb := '{}'; k text; did bigint; f jsonb; iid bigint; vid bigint; ref text; m text[]; cvid bigint; total int := 0; bl boolean := false; pb boolean;
begin
  perform registry.check_kind(kind);
  if b ? 'blueprint' then
    if jsonb_typeof(b -> 'blueprint') <> 'boolean' then perform registry.fail('NR422', 'blueprint must be true or false'); end if;
    bl := kind = 'package' and (b ->> 'blueprint')::boolean; -- contracts ignore the flag
  end if;
  select * into r from registry.require_role(token, h, array['owner', 'publisher']);
  if n !~ '^[a-z0-9][a-z0-9_-]{0,63}$' then perform registry.fail('NR422', 'name: 1-64 chars of a-z, 0-9, _, -'); end if;
  if not registry.valid_version(ver) then perform registry.fail('NR422', 'version must look like 1, 1.2, 1.2.3 or 1.2.3-rc.1'); end if;
  if jsonb_typeof(b -> 'description') not in ('string', 'null') and b ? 'description' then perform registry.fail('NR422', 'description must be text'); end if;
  if length(descr) > 2000 then perform registry.fail('NR422', 'description is limited to 2000 characters'); end if;
  if jsonb_typeof(files) is distinct from 'array' or jsonb_array_length(files) not between 1 and 200 then
    perform registry.fail('NR422', 'files must be a list of 1 to 200 {path, content} entries');
  end if;
  for f in select * from jsonb_array_elements(files) loop
    if jsonb_typeof(f) <> 'object' or jsonb_typeof(f -> 'path') is distinct from 'string' or jsonb_typeof(f -> 'content') is distinct from 'string' then
      perform registry.fail('NR422', 'every file needs a text path and text content');
    end if;
    if f ->> 'path' !~ '^([a-z0-9_./-]+\.nrv|nerva\.toml|README\.md|ARCHITECTURE\.md|BLUEPRINT\.json)$' or f ->> 'path' like '%..%' or f ->> 'path' like '/%' then
      perform registry.fail('NR422', 'file path not allowed: ' || left(f ->> 'path', 80));
    end if;
  end loop;
  if (select count(distinct x ->> 'path') from jsonb_array_elements(files) x) <> jsonb_array_length(files) then
    perform registry.fail('NR422', 'file paths must be unique');
  end if;
  if b ? 'license' then
    if jsonb_typeof(b -> 'license') <> 'string' or b ->> 'license' !~ '^[A-Za-z0-9.+() -]{1,64}$' then perform registry.fail('NR422', 'license: an SPDX-style expression of up to 64 characters'); end if;
    meta := meta || jsonb_build_object('license', b -> 'license');
  end if;
  foreach k in array array['repository', 'homepage'] loop
    if b ? k then
      if jsonb_typeof(b -> k) <> 'string' or b ->> k !~ '^https?://[^ ]{1,190}$' then perform registry.fail('NR422', k || ' must be an http(s) URL of up to 200 characters'); end if;
      meta := meta || jsonb_build_object(k, b -> k);
    end if;
  end loop;
  if b ? 'keywords' then
    if jsonb_typeof(b -> 'keywords') <> 'array' or jsonb_array_length(b -> 'keywords') > 5
       or exists (select 1 from jsonb_array_elements(b -> 'keywords') x where jsonb_typeof(x) <> 'string' or x #>> '{}' !~ '^[a-z0-9][a-z0-9_-]{0,19}$') then
      perform registry.fail('NR422', 'keywords: up to 5 of 1-20 chars of a-z, 0-9, _, -');
    end if;
    meta := meta || jsonb_build_object('keywords', b -> 'keywords');
  end if;
  if bl and not exists (select 1 from jsonb_array_elements(files) x where x ->> 'path' = 'ARCHITECTURE.md') then
    perform registry.fail('NR422', 'a blueprint needs ARCHITECTURE.md');
  end if;
  if kind = 'package' then
    insert into packages (account_id, name, blueprint) values (r.aid, n, bl) on conflict (account_id, name) do nothing;
    select p.blueprint into pb from packages p where p.account_id = r.aid and p.name = n;
    if pb <> bl then perform registry.fail('NR409', h || '.' || n || ' is ' || case when pb then 'a blueprint' else 'not a blueprint' end || '; a version cannot change that'); end if;
  else
    insert into contracts (account_id, name) values (r.aid, n) on conflict (account_id, name) do nothing;
  end if;
  execute format('select id from %I where account_id = $1 and name = $2', kind || 's') into iid using r.aid, n;
  execute format('select id from %I where %I = $1 and version = $2', kind || '_versions', kind || '_id') into vid using iid, ver;
  if vid is not null then perform registry.fail('NR409', h || '.' || n || '@' || ver || ' already exists'); end if;
  execute format('insert into %I (%I, version, version_key, description, files, published_by, meta) values ($1, $2, registry.version_key($2), $3, $4, $5, $6) returning id',
    kind || '_versions', kind || '_id') into vid using iid, ver, descr, files, r.uid, meta;
  if b ? 'archive' then
    if jsonb_typeof(b -> 'archive') <> 'string' or b ->> 'archive' !~ '^([0-9a-f][0-9a-f])+$' or length(b ->> 'archive') > 16777216 then
      perform registry.fail('NR422', 'bad archive');
    end if;
    insert into archives (kind, version_id, data) values (kind, vid, decode(b ->> 'archive', 'hex'));
  end if;
  if kind = 'package' and b ? 'satisfies' then
    if jsonb_typeof(b -> 'satisfies') <> 'array' then perform registry.fail('NR422', 'satisfies must be a list of owner.contract@version'); end if;
    for ref in select jsonb_array_elements_text(b -> 'satisfies') loop
      m := regexp_match(ref, '^([a-z][a-z0-9-]{1,38})\.([a-z0-9][a-z0-9_-]{0,63})@([0-9A-Za-z.-]{1,40})$');
      if m is null then perform registry.fail('NR422', 'bad contract reference: ' || left(ref, 80)); end if;
      select cv.id into cvid from contract_versions cv join contracts c on c.id = cv.contract_id join accounts a on a.id = c.account_id
        where a.handle = m[1] and c.name = m[2] and cv.version = m[3];
      if cvid is null then perform registry.fail('NR422', 'no such contract version: ' || ref); end if;
      insert into satisfies (package_version_id, contract_version_id) values (vid, cvid) on conflict do nothing;
    end loop;
  end if;
  if b ? 'dependencies' then
    if kind <> 'package' then perform registry.fail('NR422', 'only packages have dependencies'); end if;
    if jsonb_typeof(b -> 'dependencies') <> 'array' or jsonb_array_length(b -> 'dependencies') > 50 then perform registry.fail('NR422', 'dependencies must be a list of up to 50 owner.package@version'); end if;
    for ref in select jsonb_array_elements_text(b -> 'dependencies') loop
      m := regexp_match(ref, '^([a-z][a-z0-9-]{1,38})\.([a-z0-9][a-z0-9_-]{0,63})@([0-9A-Za-z.,<>=~^* -]{1,64})$');
      if m is null then perform registry.fail('NR422', 'bad dependency reference: ' || left(ref, 80)); end if;
      select pv.id into did from package_versions pv join packages p on p.id = pv.package_id join accounts a on a.id = p.account_id
        where a.handle = m[1] and p.name = m[2] order by pv.version_key desc limit 1;
      if did is not null then
        insert into dependencies (package_version_id, dependency_id, requirement) values (vid, did, m[3]) on conflict do nothing;
      else
        -- a package may also depend on a contract (the interface it implements, or types it uses)
        select cv.id into cvid from contract_versions cv join contracts c on c.id = cv.contract_id join accounts a on a.id = c.account_id
          where a.handle = m[1] and c.name = m[2] order by cv.version_key desc limit 1;
        if cvid is null then perform registry.fail('NR422', 'no such package or contract: ' || m[1] || '.' || m[2]); end if;
        insert into contract_dependencies (package_version_id, contract_version_id, requirement) values (vid, cvid, m[3]) on conflict do nothing;
      end if;
    end loop;
  end if;
  return jsonb_build_object('kind', kind, 'owner', h, 'name', n, 'version', ver);
end $$;

create or replace function registry.get_item(kind text, h text, n text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb; iid bigint;
begin
  perform registry.check_kind(kind);
  execute format('select i.id from %I i join accounts a on a.id = i.account_id where a.handle = $1 and i.name = $2', kind || 's') into iid using h, n;
  if iid is null then perform registry.fail('NR404', 'no ' || kind || ' ' || h || '.' || n); end if;
  execute format('select jsonb_build_object(''name'', $2, ''owner'', $1, ''versions'', coalesce(jsonb_agg(v.version order by v.version_key desc), ''[]''), ''version_info'', coalesce(jsonb_agg(jsonb_build_object(''version'', v.version, ''created_at'', v.created_at, ''size_bytes'', v.size_bytes, ''license'', v.meta -> ''license'', ''withdrawn'', exists (select 1 from withdrawals y where y.kind = $4 and y.version_id = v.id), ''downloads'', coalesce((select d.n from downloads d where d.kind = $4 and d.version_id = v.id), 0)) order by v.version_key desc), ''[]'')) from %I v where v.%I = $3',
    kind || '_versions', kind || '_id') into res using h, n, iid, kind;
  res := res || jsonb_build_object('downloads', (select coalesce(sum((x ->> 'downloads')::bigint), 0) from jsonb_array_elements(res -> 'version_info') x));
  if kind = 'package' then
    res := res || jsonb_build_object('blueprint', (select blueprint from packages where id = iid));
    res := res || jsonb_build_object('dependents', coalesce((
      select jsonb_agg(jsonb_build_object('owner', a.handle, 'name', p.name) order by a.handle, p.name)
      from (select distinct pv.package_id from dependencies d
              join package_versions dv on dv.id = d.dependency_id and dv.package_id = iid
              join package_versions pv on pv.id = d.package_version_id) dp
      join packages p on p.id = dp.package_id join accounts a on a.id = p.account_id), '[]'));
  end if;
  if kind = 'contract' then
    res := res || jsonb_build_object('satisfied_by', coalesce((
      select jsonb_agg(jsonb_build_object('owner', pa.handle, 'name', p.name, 'version', pv.version, 'contract_version', cv.version, 'status', s.status)
                       order by pa.handle, p.name, pv.version_key desc)
      from contract_versions cv
      join satisfies s on s.contract_version_id = cv.id
      join package_versions pv on pv.id = s.package_version_id
      join packages p on p.id = pv.package_id
      join accounts pa on pa.id = p.account_id
      where cv.contract_id = iid), '[]'));
  end if;
  return res;
end $$;

create or replace function registry.list_items(kind text, h text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb;
begin
  perform registry.check_kind(kind);
  if not exists (select 1 from accounts where handle = h) then perform registry.fail('NR404', 'no account ' || h); end if;
  execute format($q$
    select coalesce(jsonb_agg(jsonb_build_object('name', i.name,
             'latest', (select v.version from %2$I v where v.%3$I = i.id and not exists (select 1 from withdrawals y where y.kind = $2 and y.version_id = v.id) order by (v.version !~ '-') desc, v.version_key desc limit 1),
             'versions', (select count(*) from %2$I v where v.%3$I = i.id)) || %4$s order by i.name), '[]')
    from %1$I i join accounts a on a.id = i.account_id where a.handle = $1 $q$,
    kind || 's', kind || '_versions', kind || '_id',
    -- a contract card also says how many packages claim to satisfy any version of it
    case when kind = 'contract' then $e$jsonb_build_object('implementations', (select count(distinct pv.package_id)
        from satisfies s join contract_versions cv on cv.id = s.contract_version_id
        join package_versions pv on pv.id = s.package_version_id where cv.contract_id = i.id))$e$ else $e$jsonb_build_object('blueprint', i.blueprint)$e$ end) into res using h, rtrim(kind);
  return res;
end $$;
