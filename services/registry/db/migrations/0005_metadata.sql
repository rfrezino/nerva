-- Package metadata (like Cargo.toml's [package]) and size, shown by the registry pages.
-- `meta` holds license, repository, homepage and keywords, validated by publish. Size is generated (it also
-- covers existing versions, which a trigger keeps from being updated).
create function registry.files_size(files jsonb) returns int
language sql immutable as $$ select coalesce(sum(octet_length(x ->> 'content')), 0)::int from jsonb_array_elements(files) x $$;

alter table registry.contract_versions add column meta jsonb not null default '{}', add column size_bytes int generated always as (registry.files_size(files)) stored;
alter table registry.package_versions add column meta jsonb not null default '{}', add column size_bytes int generated always as (registry.files_size(files)) stored;

create or replace function registry.publish(token text, kind text, h text, n text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; b jsonb := registry.obj(body); ver text := registry.str(b, 'version'); descr text := coalesce(b ->> 'description', '');
        files jsonb := b -> 'files'; meta jsonb := '{}'; k text; f jsonb; iid bigint; vid bigint; ref text; m text[]; cvid bigint; total int := 0;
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
  return jsonb_build_object('kind', kind, 'owner', h, 'name', n, 'version', ver);
end $$;

create or replace function registry.get_version(kind text, h text, n text, ver text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb; vid bigint;
begin
  perform registry.check_kind(kind);
  execute format('select v.id, jsonb_build_object(''owner'', $1, ''name'', $2, ''version'', v.version, ''description'', v.description, ''files'', v.files, ''source_sha256'', v.source_sha256, ''meta'', v.meta, ''size_bytes'', v.size_bytes, ''created_at'', v.created_at, ''published_by'', (select email from users where id = v.published_by))
                  from %I v join %I i on i.id = v.%I join accounts a on a.id = i.account_id where a.handle = $1 and i.name = $2 and v.version = $3',
    kind || '_versions', kind || 's', kind || '_id') into vid, res using h, n, ver;
  if vid is null then perform registry.fail('NR404', 'no such version'); end if;
  if kind = 'package' then
    res := res || jsonb_build_object('satisfies', coalesce((
      select jsonb_agg(jsonb_build_object('ref', ca.handle || '.' || c.name || '@' || cv.version, 'status', s.status) order by ca.handle, c.name)
      from satisfies s join contract_versions cv on cv.id = s.contract_version_id
      join contracts c on c.id = cv.contract_id join accounts ca on ca.id = c.account_id
      where s.package_version_id = vid), '[]'));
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
  execute format('select jsonb_build_object(''name'', $2, ''owner'', $1, ''versions'', coalesce(jsonb_agg(v.version order by v.version_key desc), ''[]''), ''version_info'', coalesce(jsonb_agg(jsonb_build_object(''version'', v.version, ''created_at'', v.created_at, ''size_bytes'', v.size_bytes, ''license'', v.meta -> ''license'') order by v.version_key desc), ''[]'')) from %I v where v.%I = $3',
    kind || '_versions', kind || '_id') into res using h, n, iid;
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
