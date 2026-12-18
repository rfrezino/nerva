-- Dependencies between packages, withdrawing, download counts, and no publisher email in responses.
-- Withdrawals and downloads live beside the immutable version rows instead of changing them.
create table registry.dependencies (
  package_version_id bigint not null references registry.package_versions,
  dependency_id bigint not null references registry.package_versions,
  primary key (package_version_id, dependency_id)
);
create trigger dependencies_immutable before update or delete on registry.dependencies
  for each row execute function registry.forbid_change();
create index on registry.dependencies (dependency_id);

create table registry.withdrawals (
  kind text not null check (kind in ('contract', 'package')),
  version_id bigint not null,
  at timestamptz not null default now(),
  primary key (kind, version_id)
);
create table registry.downloads (
  kind text not null check (kind in ('contract', 'package')),
  version_id bigint not null,
  n bigint not null default 0,
  primary key (kind, version_id)
);

create or replace function registry.publish(token text, kind text, h text, n text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; b jsonb := registry.obj(body); ver text := registry.str(b, 'version'); descr text := coalesce(b ->> 'description', '');
        files jsonb := b -> 'files'; meta jsonb := '{}'; k text; did bigint; f jsonb; iid bigint; vid bigint; ref text; m text[]; cvid bigint; total int := 0;
begin
  perform registry.check_kind(kind);
  select * into r from registry.require_role(token, h, array['owner', 'publisher']);
  if n !~ '^[a-z0-9][a-z0-9_-]{0,63}$' then perform registry.fail('NR422', 'name: 1-64 chars of a-z, 0-9, _, -'); end if;
  if ver !~ '^[0-9]+(\.[0-9]+){0,2}$' or length(ver) > 20 then perform registry.fail('NR422', 'version must look like 1, 1.2 or 1.2.3'); end if;
  if jsonb_typeof(b -> 'description') not in ('string', 'null') and b ? 'description' then perform registry.fail('NR422', 'description must be text'); end if;
  if length(descr) > 2000 then perform registry.fail('NR422', 'description is limited to 2000 characters'); end if;
  if jsonb_typeof(files) is distinct from 'array' or jsonb_array_length(files) not between 1 and 200 then
    perform registry.fail('NR422', 'files must be a list of 1 to 200 {path, content} entries');
  end if;
  for f in select * from jsonb_array_elements(files) loop
    if jsonb_typeof(f) <> 'object' or jsonb_typeof(f -> 'path') is distinct from 'string' or jsonb_typeof(f -> 'content') is distinct from 'string' then
      perform registry.fail('NR422', 'every file needs a text path and text content');
    end if;
    if f ->> 'path' !~ '^([a-z0-9_./-]+\.nrv|nerva\.toml|README\.md)$' or f ->> 'path' like '%..%' or f ->> 'path' like '/%' then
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
  execute format('insert into %I (account_id, name) values ($1, $2) on conflict (account_id, name) do nothing', kind || 's') using r.aid, n;
  execute format('select id from %I where account_id = $1 and name = $2', kind || 's') into iid using r.aid, n;
  execute format('select id from %I where %I = $1 and version = $2', kind || '_versions', kind || '_id') into vid using iid, ver;
  if vid is not null then perform registry.fail('NR409', h || '.' || n || '@' || ver || ' already exists'); end if;
  execute format('insert into %I (%I, version, version_key, description, files, published_by, meta) values ($1, $2, string_to_array($2, ''.'')::int[], $3, $4, $5, $6) returning id',
    kind || '_versions', kind || '_id') into vid using iid, ver, descr, files, r.uid, meta;
  if kind = 'package' and b ? 'satisfies' then
    if jsonb_typeof(b -> 'satisfies') <> 'array' then perform registry.fail('NR422', 'satisfies must be a list of owner.contract@version'); end if;
    for ref in select jsonb_array_elements_text(b -> 'satisfies') loop
      m := regexp_match(ref, '^([a-z][a-z0-9-]{1,38})\.([a-z0-9][a-z0-9_-]{0,63})@([0-9]+(\.[0-9]+){0,2})$');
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
      m := regexp_match(ref, '^([a-z][a-z0-9-]{1,38})\.([a-z0-9][a-z0-9_-]{0,63})@([0-9]+(\.[0-9]+){0,2})$');
      if m is null then perform registry.fail('NR422', 'bad dependency reference: ' || left(ref, 80)); end if;
      select pv.id into did from package_versions pv join packages p on p.id = pv.package_id join accounts a on a.id = p.account_id
        where a.handle = m[1] and p.name = m[2] and pv.version = m[3];
      if did is null then perform registry.fail('NR422', 'no such package version: ' || ref); end if;
      insert into dependencies (package_version_id, dependency_id) values (vid, did) on conflict do nothing;
    end loop;
  end if;
  return jsonb_build_object('kind', kind, 'owner', h, 'name', n, 'version', ver);
end $$;

create or replace function registry.get_version(kind text, h text, n text, ver text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb; vid bigint;
begin
  perform registry.check_kind(kind);
  execute format('select v.id, jsonb_build_object(''owner'', $1, ''name'', $2, ''version'', v.version, ''description'', v.description, ''files'', v.files, ''source_sha256'', v.source_sha256, ''meta'', v.meta, ''size_bytes'', v.size_bytes, ''created_at'', v.created_at, ''published_by'', (select a.handle from memberships m join accounts a on a.id = m.account_id where m.user_id = v.published_by and a.kind = ''person'' order by m.account_id limit 1),
                  ''withdrawn'', exists (select 1 from withdrawals y where y.kind = $4 and y.version_id = v.id), ''downloads'', coalesce((select d.n from downloads d where d.kind = $4 and d.version_id = v.id), 0))
                  from %I v join %I i on i.id = v.%I join accounts a on a.id = i.account_id where a.handle = $1 and i.name = $2 and v.version = $3',
    kind || '_versions', kind || 's', kind || '_id') into vid, res using h, n, ver, kind;
  if vid is null then perform registry.fail('NR404', 'no such version'); end if;
  if kind = 'package' then
    res := res || jsonb_build_object('satisfies', coalesce((
      select jsonb_agg(jsonb_build_object('ref', ca.handle || '.' || c.name || '@' || cv.version, 'status', s.status) order by ca.handle, c.name)
      from satisfies s join contract_versions cv on cv.id = s.contract_version_id
      join contracts c on c.id = cv.contract_id join accounts ca on ca.id = c.account_id
      where s.package_version_id = vid), '[]'),
      'dependencies', coalesce((
        select jsonb_agg(da.handle || '.' || dp.name || '@' || dv.version order by da.handle, dp.name)
        from dependencies d join package_versions dv on dv.id = d.dependency_id
        join packages dp on dp.id = dv.package_id join accounts da on da.id = dp.account_id
        where d.package_version_id = vid), '[]'));
  end if;
  return res;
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
             'latest', (select v.version from %2$I v where v.%3$I = i.id and not exists (select 1 from withdrawals y where y.kind = $2 and y.version_id = v.id) order by v.version_key desc limit 1),
             'versions', (select count(*) from %2$I v where v.%3$I = i.id)) order by i.name), '[]')
    from %1$I i join accounts a on a.id = i.account_id where a.handle = $1 $q$,
    kind || 's', kind || '_versions', kind || '_id') into res using h, rtrim(kind);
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
    order by created_at desc limit 20
  ) newest
$$;

-- A withdrawn version stays readable and resolvable by exact version, but is no longer "latest" or recent.
create or replace function registry.withdraw(token text, kind text, h text, n text, ver text, flag boolean) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; vid bigint;
begin
  perform registry.check_kind(kind);
  select * into r from registry.require_role(token, h, array['owner', 'publisher']);
  execute format('select v.id from %I v join %I i on i.id = v.%I where i.account_id = $1 and i.name = $2 and v.version = $3',
    kind || '_versions', kind || 's', kind || '_id') into vid using r.aid, n, ver;
  if vid is null then perform registry.fail('NR404', 'no such version'); end if;
  if flag then insert into withdrawals (kind, version_id) values (kind, vid) on conflict do nothing;
  else delete from withdrawals y where y.kind = withdraw.kind and y.version_id = vid; end if;
  return jsonb_build_object('withdrawn', flag);
end $$;

-- Same answer as get_version, and the download is counted.
create or replace function registry.download(kind text, h text, n text, ver text) returns jsonb
language plpgsql set search_path = registry, public as $$
declare res jsonb; vid bigint;
begin
  res := registry.get_version(kind, h, n, ver);
  execute format('select v.id from %I v join %I i on i.id = v.%I join accounts a on a.id = i.account_id where a.handle = $1 and i.name = $2 and v.version = $3',
    kind || '_versions', kind || 's', kind || '_id') into vid using h, n, ver;
  insert into downloads (kind, version_id, n) values (kind, vid, 1) on conflict on constraint downloads_pkey do update set n = downloads.n + 1;
  return res;
end $$;
