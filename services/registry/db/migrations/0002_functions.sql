-- One function per API route. Each takes the bearer token (empty text when absent) first and returns one jsonb value.
-- Errors are raised with SQLSTATE NR400/401/403/404/409/422; the Nerva service turns NR### into HTTP ###.
-- Kind-generic functions take kind = 'contract' | 'package' and pick the tables with format().

create function registry.fail(code text, msg text) returns void language plpgsql as $$
begin
  raise exception using errcode = code, message = msg;
end $$;

create function registry.obj(body jsonb) returns jsonb language plpgsql immutable as $$
begin
  if jsonb_typeof(body) is distinct from 'object' then
    perform registry.fail('NR400', 'the body must be a JSON object');
  end if;
  return body;
end $$;

-- Text field of an object, required to be a JSON string.
create function registry.str(body jsonb, key text) returns text language plpgsql immutable as $$
begin
  if jsonb_typeof(body -> key) is distinct from 'string' then
    perform registry.fail('NR422', key || ' is required and must be text');
  end if;
  return body ->> key;
end $$;

create function registry.new_token(uid bigint, tname text) returns jsonb
language plpgsql set search_path = registry, public as $$
declare raw text := encode(gen_random_bytes(24), 'hex'); tid bigint;
begin
  insert into tokens (user_id, name, token_hash) values (uid, tname, encode(digest(raw, 'sha256'), 'hex')) returning id into tid;
  return jsonb_build_object('id', tid, 'name', tname, 'token', raw);
end $$;

-- User id for a token, or null (anonymous).
create function registry.user_of(token text) returns bigint
language sql stable set search_path = registry, public as $$
  select user_id from tokens where token_hash = encode(digest(coalesce(token, ''), 'sha256'), 'hex') and revoked_at is null
$$;

create function registry.auth(token text) returns bigint language plpgsql stable as $$
declare uid bigint := registry.user_of(token);
begin
  if uid is null then perform registry.fail('NR401', 'a valid token is required'); end if;
  return uid;
end $$;

-- Role of the user in the account with this handle; null when not a member.
create function registry.role_in(uid bigint, h text) returns text
language sql stable set search_path = registry, public as $$
  select m.role from memberships m join accounts a on a.id = m.account_id where a.handle = h and m.user_id = uid
$$;

-- Authenticates and requires one of the roles in the account; returns the user id and the account id.
create function registry.require_role(token text, h text, roles text[], out uid bigint, out aid bigint)
language plpgsql stable set search_path = registry, public as $$
declare r text;
begin
  uid := registry.auth(token);
  select id into aid from accounts where handle = h;
  if aid is null then perform registry.fail('NR404', 'no account ' || h); end if;
  r := registry.role_in(uid, h);
  if r is null or not (r = any (roles)) then perform registry.fail('NR403', 'you may not do this in ' || h); end if;
end $$;

create function registry.signup(body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare b jsonb := registry.obj(body); h text := registry.str(b, 'handle'); e text := lower(registry.str(b, 'email'));
        p text := registry.str(b, 'password'); uid bigint; aid bigint; t jsonb;
begin
  if h !~ '^[a-z][a-z0-9-]{1,38}$' then perform registry.fail('NR422', 'handle: 2-39 chars of a-z, 0-9, -, starting with a letter'); end if;
  if e !~ '^[^@ ]+@[^@ ]+$' then perform registry.fail('NR422', 'email is not valid'); end if;
  if length(p) < 10 then perform registry.fail('NR422', 'password needs at least 10 characters'); end if;
  if exists (select 1 from accounts where handle = h) then perform registry.fail('NR409', 'handle ' || h || ' is taken'); end if;
  if exists (select 1 from users where email = e) then perform registry.fail('NR409', 'email is already registered'); end if;
  insert into users (email, password_hash) values (e, crypt(p, gen_salt('bf'))) returning id into uid;
  insert into accounts (handle, kind, name) values (h, 'person', h) returning id into aid;
  insert into memberships values (aid, uid, 'owner');
  t := registry.new_token(uid, 'session');
  return jsonb_build_object('token', t -> 'token', 'id', t -> 'id', 'account', jsonb_build_object('handle', h, 'kind', 'person'));
end $$;

create function registry.login(body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare b jsonb := registry.obj(body); uid bigint; t jsonb;
begin
  select id into uid from users where email = lower(registry.str(b, 'email')) and password_hash = crypt(registry.str(b, 'password'), password_hash);
  if uid is null then perform registry.fail('NR401', 'wrong email or password'); end if;
  t := registry.new_token(uid, 'session');
  return jsonb_build_object('token', t -> 'token', 'id', t -> 'id');
end $$;

create function registry.me(token text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare uid bigint := registry.auth(token);
begin
  return jsonb_build_object('email', (select email from users where id = uid),
    'accounts', coalesce((select jsonb_agg(jsonb_build_object('handle', a.handle, 'kind', a.kind, 'role', m.role) order by a.handle)
                          from memberships m join accounts a on a.id = m.account_id where m.user_id = uid), '[]'));
end $$;

create function registry.create_token(token text, body jsonb) returns jsonb language plpgsql as $$
begin
  return registry.new_token(registry.auth(token), registry.str(registry.obj(body), 'name'));
end $$;

create function registry.list_tokens(token text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare uid bigint := registry.auth(token);
begin
  return coalesce((select jsonb_agg(jsonb_build_object('id', id, 'name', name, 'created_at', created_at) order by id)
                   from tokens where user_id = uid and revoked_at is null), '[]');
end $$;

create function registry.revoke_token(token text, id text) returns jsonb
language plpgsql set search_path = registry, public as $$
declare uid bigint := registry.auth(token); n int;
begin
  if id !~ '^[0-9]{1,18}$' then perform registry.fail('NR404', 'no such token'); end if;
  update tokens set revoked_at = now() where tokens.id = revoke_token.id::bigint and user_id = uid and revoked_at is null;
  get diagnostics n = row_count;
  if n = 0 then perform registry.fail('NR404', 'no such token'); end if;
  return '{}';
end $$;

create function registry.create_org(token text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare uid bigint := registry.auth(token); b jsonb := registry.obj(body); h text := registry.str(b, 'handle');
        n text := registry.str(b, 'name'); aid bigint;
begin
  if h !~ '^[a-z][a-z0-9-]{1,38}$' then perform registry.fail('NR422', 'handle: 2-39 chars of a-z, 0-9, -, starting with a letter'); end if;
  if length(n) not between 1 and 100 then perform registry.fail('NR422', 'name must be 1-100 characters'); end if;
  if exists (select 1 from accounts where handle = h) then perform registry.fail('NR409', 'handle ' || h || ' is taken'); end if;
  insert into accounts (handle, kind, name) values (h, 'organization', n) returning id into aid;
  insert into memberships values (aid, uid, 'owner');
  return jsonb_build_object('handle', h, 'kind', 'organization', 'name', n, 'verified', false);
end $$;

create function registry.get_account(token text, h text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare a accounts; uid bigint := registry.user_of(token); res jsonb;
begin
  select * into a from accounts where handle = h;
  if a.id is null then perform registry.fail('NR404', 'no account ' || h); end if;
  res := jsonb_build_object('handle', a.handle, 'kind', a.kind, 'name', a.name, 'verified', a.verified);
  if uid is not null and registry.role_in(uid, h) is not null then
    res := res || jsonb_build_object('members', (select jsonb_agg(jsonb_build_object('email', u.email, 'role', m.role) order by u.email)
                                                 from memberships m join users u on u.id = m.user_id where m.account_id = a.id));
  end if;
  return res;
end $$;

create function registry.put_member(token text, h text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; b jsonb := registry.obj(body); e text := lower(registry.str(b, 'email')); ro text := registry.str(b, 'role');
        target bigint; kind_ text; old text;
begin
  select * into r from registry.require_role(token, h, array['owner']);
  select kind into kind_ from accounts where id = r.aid;
  if kind_ = 'person' then perform registry.fail('NR422', 'a person account has only its owner'); end if;
  if ro not in ('owner', 'publisher', 'member') then perform registry.fail('NR422', 'role must be owner, publisher or member'); end if;
  select id into target from users where email = e;
  if target is null then perform registry.fail('NR404', 'no user with that email'); end if;
  select role into old from memberships where account_id = r.aid and user_id = target;
  if old = 'owner' and ro <> 'owner' and (select count(*) from memberships where account_id = r.aid and role = 'owner') = 1 then
    perform registry.fail('NR409', 'an account needs at least one owner');
  end if;
  insert into memberships values (r.aid, target, ro) on conflict (account_id, user_id) do update set role = excluded.role;
  return jsonb_build_object('email', e, 'role', ro);
end $$;

create function registry.remove_member(token text, h text, email text) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; target bigint; old text; kind_ text;
begin
  select * into r from registry.require_role(token, h, array['owner']);
  select kind into kind_ from accounts where id = r.aid;
  if kind_ = 'person' then perform registry.fail('NR422', 'a person account has only its owner'); end if;
  select u.id, m.role into target, old from users u join memberships m on m.user_id = u.id
    where u.email = lower(remove_member.email) and m.account_id = r.aid;
  if target is null then perform registry.fail('NR404', 'not a member'); end if;
  if old = 'owner' and (select count(*) from memberships where account_id = r.aid and role = 'owner') = 1 then
    perform registry.fail('NR409', 'an account needs at least one owner');
  end if;
  delete from memberships where account_id = r.aid and user_id = target;
  return '{}';
end $$;

create function registry.check_kind(kind text) returns void language plpgsql immutable as $$
begin
  if kind not in ('contract', 'package') then perform registry.fail('NR400', 'kind must be contract or package'); end if;
end $$;

create function registry.list_items(kind text, h text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb;
begin
  perform registry.check_kind(kind);
  if not exists (select 1 from accounts where handle = h) then perform registry.fail('NR404', 'no account ' || h); end if;
  execute format($q$
    select coalesce(jsonb_agg(jsonb_build_object('name', i.name,
             'latest', (select v.version from %2$I v where v.%3$I = i.id order by v.version_key desc limit 1),
             'versions', (select count(*) from %2$I v where v.%3$I = i.id)) order by i.name), '[]')
    from %1$I i join accounts a on a.id = i.account_id where a.handle = $1 $q$,
    kind || 's', kind || '_versions', kind || '_id') into res using h;
  return res;
end $$;

create function registry.get_item(kind text, h text, n text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb; iid bigint;
begin
  perform registry.check_kind(kind);
  execute format('select i.id from %I i join accounts a on a.id = i.account_id where a.handle = $1 and i.name = $2', kind || 's') into iid using h, n;
  if iid is null then perform registry.fail('NR404', 'no ' || kind || ' ' || h || '.' || n); end if;
  execute format('select jsonb_build_object(''name'', $2, ''owner'', $1, ''versions'', coalesce(jsonb_agg(v.version order by v.version_key desc), ''[]'')) from %I v where v.%I = $3',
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

create function registry.get_version(kind text, h text, n text, ver text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb; vid bigint;
begin
  perform registry.check_kind(kind);
  execute format('select v.id, jsonb_build_object(''owner'', $1, ''name'', $2, ''version'', v.version, ''description'', v.description, ''files'', v.files, ''created_at'', v.created_at, ''published_by'', (select email from users where id = v.published_by))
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

create function registry.publish(token text, kind text, h text, n text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare r record; b jsonb := registry.obj(body); ver text := registry.str(b, 'version'); descr text := coalesce(b ->> 'description', '');
        files jsonb := b -> 'files'; f jsonb; iid bigint; vid bigint; ref text; m text[]; cvid bigint; total int := 0;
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
  execute format('insert into %I (account_id, name) values ($1, $2) on conflict (account_id, name) do nothing', kind || 's') using r.aid, n;
  execute format('select id from %I where account_id = $1 and name = $2', kind || 's') into iid using r.aid, n;
  execute format('select id from %I where %I = $1 and version = $2', kind || '_versions', kind || '_id') into vid using iid, ver;
  if vid is not null then perform registry.fail('NR409', h || '.' || n || '@' || ver || ' already exists'); end if;
  execute format('insert into %I (%I, version, version_key, description, files, published_by) values ($1, $2, string_to_array($2, ''.'')::int[], $3, $4, $5) returning id',
    kind || '_versions', kind || '_id') into vid using iid, ver, descr, files, r.uid;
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

create function registry.search(term text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare t text := lower(coalesce(term, '')); res jsonb;
begin
  if t !~ '^[a-z0-9._-]{1,64}$' then perform registry.fail('NR400', 'search term: 1-64 chars of a-z, 0-9, ., _, -'); end if;
  select jsonb_build_object(
    'contracts', coalesce((select jsonb_agg(jsonb_build_object('owner', a.handle, 'name', c.name) order by a.handle, c.name)
                 from contracts c join accounts a on a.id = c.account_id where strpos(a.handle || '/' || c.name, t) > 0), '[]'),
    'packages', coalesce((select jsonb_agg(jsonb_build_object('owner', a.handle, 'name', p.name) order by a.handle, p.name)
                 from packages p join accounts a on a.id = p.account_id where strpos(a.handle || '/' || p.name, t) > 0), '[]'))
  into res;
  return res;
end $$;
