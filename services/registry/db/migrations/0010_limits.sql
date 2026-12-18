-- Limits. This is an experimental registry: every write and every read is bounded, and a refused call says which limit it hit.
-- A rate is "at most N per window" (counted in registry.rate_counters, window starts at the first call); a quota is a ceiling on
-- what exists. Rates are per signed-in user where the call carries a token, otherwise one shared counter for everyone, because
-- the API sees no client address (put a per-address limit in front, as web/nginx.conf does). A refused rate is NR429 (HTTP 429),
-- a size is NR413, a count is NR403. The unprefixed functions stay unlimited and are what the SQL tests call. GET /api/v1/limits lists them all, from registry.limit_rules.

-- Local mode (development and acceptance tests on one machine): the API opens its database connections with
-- `-c registry.local_mode=on` when REGISTRY_LOCAL_MODE is set. Then no limit is imposed and a request without a token acts as the
-- local user (the identity google:local-dev, created by the API at start). A wrong token is still refused.
create function registry.local_mode() returns boolean language sql stable as $$
  select coalesce(current_setting('registry.local_mode', true), '') = 'on'
$$;

create or replace function registry.user_of(token text) returns bigint
language sql stable set search_path = registry, public as $$
  select coalesce(
    (select user_id from tokens
      where token_hash = encode(digest(coalesce(token, ''), 'sha256'), 'hex') and revoked_at is null and (expires_at is null or expires_at > now())),
    case when coalesce(token, '') = '' and registry.local_mode()
         then (select user_id from identities where provider = 'google' and subject = 'local-dev') end)
$$;

create table registry.limit_rules (
  name text primary key,
  max bigint not null check (max > 0),
  per_seconds int check (per_seconds > 0), -- null: a quota (a ceiling), not a rate
  what text not null
);

insert into registry.limit_rules values
  ('publish', 20, 3600, 'versions published, per user'),
  ('withdraw', 30, 3600, 'withdraw and restore calls, per user'),
  ('members', 60, 3600, 'member changes, per user'),
  ('create_token', 10, 3600, 'API tokens created, per user'),
  ('sign_in', 30, 3600, 'sign-ins, per Google account'),
  ('new_accounts', 20, 3600, 'new users, for the whole registry'),
  ('download_user', 120, 3600, 'archive downloads, per signed-in user'),
  ('download_anonymous', 1200, 3600, 'archive downloads by everyone not signed in, together'),
  ('read', 6000, 3600, 'page reads (item, version, list, recent), for the whole registry'),
  ('search', 600, 3600, 'searches, for the whole registry'),
  ('version_bytes', 2097152, null, 'bytes in one published version (the whole request)'),
  ('account_bytes', 52428800, null, 'bytes stored per account (sources and archives)'),
  ('items_per_account', 100, null, 'contracts plus packages per account'),
  ('active_tokens', 20, null, 'active API tokens per user'),
  ('orgs_per_user', 5, null, 'organizations a user may own');

create table registry.rate_counters (
  key text primary key,
  window_start timestamptz not null,
  used int not null
);

-- Counts one call against the rate `lim` for `scope` (a user id, an account, or '' for everyone); raises NR429 past the maximum.
-- A call that fails for another reason (404, 403 ...) is rolled back with its count, so the limits bound the work that succeeds;
-- the per-address limit in web/nginx.conf is what bounds raw request volume.
create function registry.take(lim text, scope text) returns void
language plpgsql set search_path = registry, public as $$
declare r record; u int; ws timestamptz; per interval; wait int;
begin
  if registry.local_mode() then return; end if;
  select * into r from limit_rules where name = lim and per_seconds is not null;
  if not found then raise exception 'no rate limit named %', lim; end if;
  per := make_interval(secs => r.per_seconds);
  insert into rate_counters as c (key, window_start, used) values (lim || ':' || scope, now(), 1)
  on conflict (key) do update set
    window_start = case when c.window_start + per <= now() then now() else c.window_start end,
    used = case when c.window_start + per <= now() then 1 else c.used + 1 end
  returning c.used, c.window_start into u, ws;
  if u > r.max then
    wait := greatest(1, ceil(extract(epoch from (ws + per - now())))::int);
    perform registry.fail('NR429', format('limit reached: at most %s %s per %s; try again in %s seconds', r.max, r.what,
      case when r.per_seconds = 3600 then 'hour' when r.per_seconds = 86400 then 'day' else r.per_seconds || ' seconds' end, wait));
  end if;
  if random() < 0.01 then delete from rate_counters where window_start < now() - interval '2 days'; end if;
end $$;

create function registry.quota(lim text) returns bigint language sql stable set search_path = registry, public as $$
  select case when registry.local_mode() then 9223372036854775807 else max end from limit_rules where name = lim and per_seconds is null
$$;

create function registry.limits() returns jsonb language sql stable set search_path = registry, public as $$
  select coalesce(jsonb_agg(jsonb_build_object('name', name, 'max', max, 'per_seconds', per_seconds, 'what', what) order by per_seconds is null, name), '[]') from limit_rules
$$;

-- Bytes an account stores: the files of every version plus the archives.
create function registry.account_bytes(aid bigint) returns bigint language sql stable set search_path = registry, public as $$
  select coalesce((select sum(v.size_bytes) from contract_versions v join contracts c on c.id = v.contract_id where c.account_id = aid), 0)
       + coalesce((select sum(v.size_bytes) from package_versions v join packages p on p.id = v.package_id where p.account_id = aid), 0)
       + coalesce((select sum(octet_length(a.data)) from archives a where
           (a.kind = 'contract' and a.version_id in (select v.id from contract_versions v join contracts c on c.id = v.contract_id where c.account_id = aid))
        or (a.kind = 'package' and a.version_id in (select v.id from package_versions v join packages p on p.id = v.package_id where p.account_id = aid))), 0)
$$;

-- The API calls `registry.api_<name>`, which counts the call and then runs the function of the same name without the prefix.
-- (A function cannot be renamed here: several refer to themselves by name, as `get_version.kind`.)
create function registry.api_publish(token text, kind text, h text, n text, body jsonb) returns jsonb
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
    items := (select count(*) from contracts where account_id = aid) + (select count(*) from packages where account_id = aid);
    if items >= registry.quota('items_per_account')
       and not exists (select 1 from contracts where account_id = aid and name = n and kind = 'contract')
       and not exists (select 1 from packages where account_id = aid and name = n and kind = 'package') then
      perform registry.fail('NR403', 'limit reached: an account may hold at most ' || registry.quota('items_per_account') || ' contracts and packages');
    end if;
  end if;
  return registry.publish(token, kind, h, n, body);
end $$;

create function registry.api_withdraw(token text, kind text, h text, n text, ver text, flag boolean) returns jsonb
language plpgsql set search_path = registry, public as $$
begin
  perform registry.take('withdraw', registry.auth(token)::text);
  return registry.withdraw(token, kind, h, n, ver, flag);
end $$;

create function registry.api_put_member(token text, h text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
begin
  perform registry.take('members', registry.auth(token)::text);
  return registry.put_member(token, h, body);
end $$;

create function registry.api_remove_member(token text, h text, email text) returns jsonb
language plpgsql set search_path = registry, public as $$
begin
  perform registry.take('members', registry.auth(token)::text);
  return registry.remove_member(token, h, email);
end $$;

create function registry.api_create_token(token text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare uid bigint := registry.auth(token);
begin
  perform registry.take('create_token', uid::text);
  if (select count(*) from tokens where user_id = uid and revoked_at is null and expires_at is null) >= registry.quota('active_tokens') then
    perform registry.fail('NR403', 'limit reached: at most ' || registry.quota('active_tokens') || ' active API tokens; revoke one first');
  end if;
  return registry.create_token(token, body);
end $$;

create function registry.api_create_org(token text, body jsonb) returns jsonb
language plpgsql set search_path = registry, public as $$
declare uid bigint := registry.auth(token);
begin
  if (select count(*) from memberships m join accounts a on a.id = m.account_id where m.user_id = uid and m.role = 'owner' and a.kind = 'organization') >= registry.quota('orgs_per_user') then
    perform registry.fail('NR403', 'limit reached: you may own at most ' || registry.quota('orgs_per_user') || ' organizations');
  end if;
  return registry.create_org(token, body);
end $$;

create function registry.api_archive(token text, kind text, h text, n text, ver text) returns text
language plpgsql set search_path = registry, public as $$
declare uid bigint := registry.user_of(token);
begin
  if uid is null then perform registry.take('download_anonymous', ''); else perform registry.take('download_user', uid::text); end if;
  return registry.archive(token, kind, h, n, ver);
end $$;

create function registry.api_get_item(kind text, h text, n text) returns jsonb
language plpgsql set search_path = registry, public as $$
begin perform registry.take('read', ''); return registry.get_item(kind, h, n); end $$;

create function registry.api_get_version(kind text, h text, n text, ver text) returns jsonb
language plpgsql set search_path = registry, public as $$
begin perform registry.take('read', ''); return registry.get_version(kind, h, n, ver); end $$;

create function registry.api_list_items(kind text, h text) returns jsonb
language plpgsql set search_path = registry, public as $$
begin perform registry.take('read', ''); return registry.list_items(kind, h); end $$;

create function registry.api_recent() returns jsonb
language plpgsql set search_path = registry, public as $$
begin perform registry.take('read', ''); return registry.recent(); end $$;

create function registry.api_search(term text) returns jsonb
language plpgsql set search_path = registry, public as $$
begin perform registry.take('search', ''); return registry.search(term); end $$;

create function registry.api_sign_in(provider text, subject text, email text) returns jsonb
language plpgsql set search_path = registry, public as $$
begin
  perform registry.take('sign_in', coalesce(provider, '') || ':' || coalesce(subject, ''));
  if not exists (select 1 from identities i where i.provider = api_sign_in.provider and i.subject = api_sign_in.subject) then
    perform registry.take('new_accounts', '');
  end if;
  return registry.sign_in(provider, subject, email);
end $$;
