-- Pre-release versions (semver 2.0.0, RFC-019): 1.2.3-rc.1 on a full N.N.N. Ordered like semver, and never "latest"
-- while a stable release exists. Build metadata (+x) stays rejected.

create function registry.valid_version(ver text) returns boolean
language sql immutable as $$
  select length(ver) <= 40 and (
    ver ~ '^[0-9]+(\.[0-9]+){0,2}$'
    or ver ~ '^[0-9]+\.[0-9]+\.[0-9]+-(0|[1-9][0-9]{0,8}|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(\.(0|[1-9][0-9]{0,8}|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*$')
$$;

-- Sort key as int[], compared element by element (a shorter array first on a tie):
--   release     N.N.N        -> {N,N,N,1}
--   pre-release N.N.N-a.b    -> {N,N,N,0, <identifier>...}, so it sorts below its release and above the previous one
--   identifier  numeric n    -> {1,n}      (numeric identifiers sort below alphanumeric ones)
--               alnum "rc"   -> {2, ascii..., 0}
--   short forms (1, 1.2) keep the plain key they always had.
create function registry.version_key(ver text) returns int[]
language plpgsql immutable as $$
declare core text := split_part(ver, '-', 1); key int[] := string_to_array(split_part(ver, '-', 1), '.')::int[]; id text; i int;
begin
  if position('-' in ver) = 0 then
    return case when array_length(key, 1) = 3 then key || 1 else key end;
  end if;
  key := key || 0;
  foreach id in array string_to_array(substr(ver, length(core) + 2), '.') loop
    if id ~ '^[0-9]+$' then key := key || 1 || id::int;
    else
      key := key || 2;
      for i in 1 .. length(id) loop key := key || ascii(substr(id, i, 1)); end loop;
      key := key || 0;
    end if;
  end loop;
  return key;
end $$;

alter table registry.contract_versions drop constraint contract_versions_version_check;
alter table registry.package_versions drop constraint package_versions_version_check;
alter table registry.contract_versions add constraint contract_versions_version_check check (registry.valid_version(version));
alter table registry.package_versions add constraint package_versions_version_check check (registry.valid_version(version));
update registry.contract_versions set version_key = registry.version_key(version);
update registry.package_versions set version_key = registry.version_key(version);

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
      if did is null then perform registry.fail('NR422', 'no such package: ' || m[1] || '.' || m[2]); end if;
      insert into dependencies (package_version_id, dependency_id, requirement) values (vid, did, m[3]) on conflict do nothing;
    end loop;
  end if;
  return jsonb_build_object('kind', kind, 'owner', h, 'name', n, 'version', ver);
end $$;

-- latest: the highest non-withdrawn stable version, or the highest pre-release when there is no stable one.
create or replace function registry.list_items(kind text, h text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb;
begin
  perform registry.check_kind(kind);
  if not exists (select 1 from accounts where handle = h) then perform registry.fail('NR404', 'no account ' || h); end if;
  execute format($q$
    select coalesce(jsonb_agg(jsonb_build_object('name', i.name,
             'latest', (select v.version from %2$I v where v.%3$I = i.id and not exists (select 1 from withdrawals y where y.kind = $2 and y.version_id = v.id) order by (v.version !~ '-') desc, v.version_key desc limit 1),
             'versions', (select count(*) from %2$I v where v.%3$I = i.id)) order by i.name), '[]')
    from %1$I i join accounts a on a.id = i.account_id where a.handle = $1 $q$,
    kind || 's', kind || '_versions', kind || '_id') into res using h, rtrim(kind);
  return res;
end $$;
