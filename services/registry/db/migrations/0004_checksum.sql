-- Rust-style checksum: every version records the SHA-256 of its source files, computed by the database so it
-- cannot be forged by a client. Canonical form: files sorted by byte order of path, each as `path 0x01 content`, joined by 0x02, UTF-8.
-- A generated column also covers the versions that already exist (a trigger blocks updating them).
create function registry.files_sha256(files jsonb) returns text
language sql immutable set search_path = public as $$
  select encode(digest(convert_to(coalesce(string_agg((x ->> 'path') || E'\001' || (x ->> 'content'), E'\002' order by (x ->> 'path') collate "C"), ''), 'UTF8'), 'sha256'), 'hex')
  from jsonb_array_elements(files) x
$$;

alter table registry.contract_versions add column source_sha256 text generated always as (registry.files_sha256(files)) stored;
alter table registry.package_versions add column source_sha256 text generated always as (registry.files_sha256(files)) stored;

create or replace function registry.get_version(kind text, h text, n text, ver text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb; vid bigint;
begin
  perform registry.check_kind(kind);
  execute format('select v.id, jsonb_build_object(''owner'', $1, ''name'', $2, ''version'', v.version, ''description'', v.description, ''files'', v.files, ''source_sha256'', v.source_sha256, ''created_at'', v.created_at, ''published_by'', (select email from users where id = v.published_by))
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
