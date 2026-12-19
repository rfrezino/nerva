-- Blueprint is now called solution (the registry item with its own tables and API path): rename the tables, the column,
-- the trigger and the kind value, and republish the functions that name them. Published versions keep the files they hold
-- (they are immutable), so a version made before this migration still carries BLUEPRINT.json.
alter table registry.blueprints rename to solutions;
alter table registry.blueprint_versions rename to solution_versions;
alter table registry.solution_versions rename column blueprint_id to solution_id;
alter trigger blueprint_versions_immutable on registry.solution_versions rename to solution_versions_immutable;

alter table registry.withdrawals drop constraint if exists withdrawals_kind_check;
alter table registry.downloads drop constraint if exists downloads_kind_check;
alter table registry.archives drop constraint if exists archives_kind_check;
-- only the kind label changes; the immutability triggers are off for these updates and back on straight after
alter table registry.withdrawals disable trigger user;
alter table registry.downloads disable trigger user;
alter table registry.archives disable trigger user;
update registry.withdrawals set kind = 'solution' where kind = 'blueprint';
update registry.downloads set kind = 'solution' where kind = 'blueprint';
update registry.archives set kind = 'solution' where kind = 'blueprint';
alter table registry.withdrawals enable trigger user;
alter table registry.downloads enable trigger user;
alter table registry.archives enable trigger user;
alter table registry.withdrawals add constraint withdrawals_kind_check check (kind in ('contract', 'package', 'solution'));
alter table registry.downloads add constraint downloads_kind_check check (kind in ('contract', 'package', 'solution'));
alter table registry.archives add constraint archives_kind_check check (kind in ('contract', 'package', 'solution'));

create or replace function registry.check_kind(kind text) returns void language plpgsql immutable as $$
begin
  if kind not in ('contract', 'package', 'solution') then perform registry.fail('NR400', 'kind must be contract, package or solution'); end if;
end $$;

create or replace function registry.publish(token text, kind text, h text, n text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; b jsonb := registry.obj(body); ver text := registry.str(b, 'version'); descr text := coalesce(b ->> 'description', '');
        files jsonb := b -> 'files'; meta jsonb := '{}'; k text; did bigint; f jsonb; iid bigint; vid bigint; ref text; m text[]; cvid bigint; total int := 0;
begin
  perform registry.check_kind(kind);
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
    if f ->> 'path' !~ '^([a-z0-9_./-]+\.nrv|nerva\.toml|README\.md|ARCHITECTURE\.md|SOLUTION\.json)$' or f ->> 'path' like '%..%' or f ->> 'path' like '/%'
       or (kind <> 'solution' and f ->> 'path' in ('ARCHITECTURE.md', 'SOLUTION.json')) then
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
  if kind = 'solution' and not exists (select 1 from jsonb_array_elements(files) x where x ->> 'path' = 'ARCHITECTURE.md') then
    perform registry.fail('NR422', 'a solution needs ARCHITECTURE.md');
  end if;
  execute format('insert into %I (account_id, name) values ($1, $2) on conflict (account_id, name) do nothing', kind || 's') using r.aid, n;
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
        join package_versions pv on pv.id = s.package_version_id where cv.contract_id = i.id))$e$ else $e$'{}'::jsonb$e$ end) into res using h, rtrim(kind);
  return res;
end $$;

create or replace function registry.recent() returns jsonb
language sql stable set search_path = registry, public as $$
  select coalesce(jsonb_agg(jsonb_build_object('kind', kind, 'owner', owner, 'name', name, 'version', version,
                                               'description', description, 'created_at', created_at) order by created_at desc, id), '[]')
  from (
    (select 'contract' as kind, a.handle as owner, c.name, v.version, v.description, v.created_at, v.id
       from contract_versions v join contracts c on c.id = v.contract_id join accounts a on a.id = c.account_id
      where not exists (select 1 from withdrawals y where y.kind = 'contract' and y.version_id = v.id))
    union all
    (select 'package', a.handle, p.name, v.version, v.description, v.created_at, v.id
       from package_versions v join packages p on p.id = v.package_id join accounts a on a.id = p.account_id
      where not exists (select 1 from withdrawals y where y.kind = 'package' and y.version_id = v.id))
    union all
    (select 'solution', a.handle, b.name, v.version, v.description, v.created_at, v.id
       from solution_versions v join solutions b on b.id = v.solution_id join accounts a on a.id = b.account_id
      where not exists (select 1 from withdrawals y where y.kind = 'solution' and y.version_id = v.id))
    order by created_at desc limit 20
  ) newest
$$;

create or replace function registry.search(term text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare t text := lower(coalesce(term, '')); res jsonb;
begin
  if t !~ '^[a-z0-9._-]{1,64}$' then perform registry.fail('NR400', 'search term: 1-64 chars of a-z, 0-9, ., _, -'); end if;
  select jsonb_build_object(
    'contracts', coalesce((select jsonb_agg(jsonb_build_object('owner', a.handle, 'name', c.name) order by a.handle, c.name)
                 from contracts c join accounts a on a.id = c.account_id where strpos(a.handle || '/' || c.name, t) > 0), '[]'),
    'packages', coalesce((select jsonb_agg(jsonb_build_object('owner', a.handle, 'name', p.name) order by a.handle, p.name)
                 from packages p join accounts a on a.id = p.account_id where strpos(a.handle || '/' || p.name, t) > 0), '[]'),
    'solutions', coalesce((select jsonb_agg(jsonb_build_object('owner', a.handle, 'name', b.name) order by a.handle, b.name)
                 from solutions b join accounts a on a.id = b.account_id where strpos(a.handle || '/' || b.name, t) > 0), '[]'))
  into res;
  return res;
end $$;

create or replace function registry.account_bytes(aid bigint) returns bigint language sql stable set search_path = registry, public as $$
  select coalesce((select sum(v.size_bytes) from contract_versions v join contracts c on c.id = v.contract_id where c.account_id = aid), 0)
       + coalesce((select sum(v.size_bytes) from package_versions v join packages p on p.id = v.package_id where p.account_id = aid), 0)
       + coalesce((select sum(v.size_bytes) from solution_versions v join solutions b on b.id = v.solution_id where b.account_id = aid), 0)
       + coalesce((select sum(octet_length(a.data)) from archives a where
           (a.kind = 'contract' and a.version_id in (select v.id from contract_versions v join contracts c on c.id = v.contract_id where c.account_id = aid))
        or (a.kind = 'package' and a.version_id in (select v.id from package_versions v join packages p on p.id = v.package_id where p.account_id = aid))
        or (a.kind = 'solution' and a.version_id in (select v.id from solution_versions v join solutions b on b.id = v.solution_id where b.account_id = aid))), 0)
$$;

create or replace function registry.api_publish(token text, kind text, h text, n text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare uid bigint := registry.auth(token); aid bigint; items bigint;
begin
  perform registry.take('publish', uid::text);
  if octet_length(body::text) > registry.quota('version_bytes') then
    perform registry.fail('NR413', 'limit reached: a version may be at most ' || registry.quota('version_bytes') || ' bytes');
  end if;
  select id into aid from accounts where accounts.handle = h;
  if aid is not null then
    if registry.account_bytes(aid) + octet_length(body::text) > registry.quota('account_bytes') then
      perform registry.fail('NR413', 'limit reached: an account may store at most ' || registry.quota('account_bytes') || ' bytes');
    end if;
    items := (select count(*) from contracts where account_id = aid) + (select count(*) from packages where account_id = aid) + (select count(*) from solutions where account_id = aid);
    if items >= registry.quota('items_per_account')
       and not exists (select 1 from contracts where account_id = aid and name = n and kind = 'contract')
       and not exists (select 1 from packages where account_id = aid and name = n and kind = 'package')
       and not exists (select 1 from solutions where account_id = aid and name = n and kind = 'solution') then
      perform registry.fail('NR403', 'limit reached: an account may hold at most ' || registry.quota('items_per_account') || ' contracts, packages and solutions');
    end if;
  end if;
  return registry.publish(token, kind, h, n, body);
end $$;
