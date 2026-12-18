-- Archives (.nrvpkg bytes stored verbatim), dependency requirements, and per-user download counting.
create table registry.archives (
  kind text not null check (kind in ('contract', 'package')),
  version_id bigint not null,
  data bytea not null,
  sha256 text generated always as (encode(sha256(data), 'hex')) stored,
  primary key (kind, version_id)
);
create trigger archives_immutable before update or delete on registry.archives
  for each row execute function registry.forbid_change();

-- The requirement as the publisher wrote it; old rows were exact, so their requirement is the referenced version.
alter table registry.dependencies disable trigger dependencies_immutable;
alter table registry.dependencies add column requirement text;
update registry.dependencies d set requirement = dv.version from registry.package_versions dv where dv.id = d.dependency_id;
alter table registry.dependencies alter column requirement set not null;
alter table registry.dependencies enable trigger dependencies_immutable;

create table registry.download_users (
  kind text not null check (kind in ('contract', 'package')),
  version_id bigint not null,
  user_id bigint not null references registry.users,
  at timestamptz not null default now(),
  primary key (kind, version_id, user_id)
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
  if b ? 'archive' then
    if jsonb_typeof(b -> 'archive') <> 'string' or b ->> 'archive' !~ '^([0-9a-f][0-9a-f])+$' or length(b ->> 'archive') > 16777216 then
      perform registry.fail('NR422', 'bad archive');
    end if;
    insert into archives (kind, version_id, data) values (kind, vid, decode(b ->> 'archive', 'hex'));
  end if;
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
      m := regexp_match(ref, '^([a-z][a-z0-9-]{1,38})\.([a-z0-9][a-z0-9_-]{0,63})@([0-9.,<>=~^* ]{1,64})$');
      if m is null then perform registry.fail('NR422', 'bad dependency reference: ' || left(ref, 80)); end if;
      select pv.id into did from package_versions pv join packages p on p.id = pv.package_id join accounts a on a.id = p.account_id
        where a.handle = m[1] and p.name = m[2] order by pv.version_key desc limit 1;
      if did is null then perform registry.fail('NR422', 'no such package: ' || m[1] || '.' || m[2]); end if;
      insert into dependencies (package_version_id, dependency_id, requirement) values (vid, did, m[3]) on conflict do nothing;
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
  res := res || jsonb_build_object('archive_sha256', (select a.sha256 from archives a where a.kind = get_version.kind and a.version_id = vid),
                                   'has_archive', exists (select 1 from archives a where a.kind = get_version.kind and a.version_id = vid));
  if kind = 'package' then
    res := res || jsonb_build_object('satisfies', coalesce((
      select jsonb_agg(jsonb_build_object('ref', ca.handle || '.' || c.name || '@' || cv.version, 'status', s.status) order by ca.handle, c.name)
      from satisfies s join contract_versions cv on cv.id = s.contract_version_id
      join contracts c on c.id = cv.contract_id join accounts ca on ca.id = c.account_id
      where s.package_version_id = vid), '[]'),
      'dependencies', coalesce((
        select jsonb_agg(da.handle || '.' || dp.name || '@' || d.requirement order by da.handle, dp.name)
        from dependencies d join package_versions dv on dv.id = d.dependency_id
        join packages dp on dp.id = dv.package_id join accounts da on da.id = dp.account_id
        where d.package_version_id = vid), '[]'));
  end if;
  return res;
end $$;

-- Archive bytes as hex. A signed-in user counts once per version; anonymous reads are served but not counted.
create function registry.archive(token text, kind text, h text, n text, ver text) returns text
language plpgsql set search_path = registry, public as $$
declare vid bigint; uid bigint := registry.user_of(token); hex text; rows int;
begin
  perform registry.check_kind(kind);
  execute format('select v.id from %I v join %I i on i.id = v.%I join accounts a on a.id = i.account_id where a.handle = $1 and i.name = $2 and v.version = $3',
    kind || '_versions', kind || 's', kind || '_id') into vid using h, n, ver;
  if vid is null then perform registry.fail('NR404', 'no such version'); end if;
  select encode(a.data, 'hex') into hex from archives a where a.kind = archive.kind and a.version_id = vid;
  if hex is null then perform registry.fail('NR404', 'no archive for this version'); end if;
  if uid is not null then
    insert into download_users (kind, version_id, user_id) values (kind, vid, uid) on conflict do nothing;
    get diagnostics rows = row_count;
    if rows = 1 then
      insert into downloads (kind, version_id, n) values (kind, vid, 1) on conflict on constraint downloads_pkey do update set n = downloads.n + 1;
    end if;
  end if;
  return hex;
end $$;

drop function registry.download(text, text, text, text);
