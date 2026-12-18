-- Sign-in is by an identity provider only (Google first); passwords are gone.
-- An identity is (provider, subject): the subject is the provider's stable user id, never the email, so a changed or
-- recycled email address cannot take over an account. Session tokens expire; tokens made on the dashboard do not.

alter table registry.users drop column password_hash;
drop function registry.signup(jsonb);
drop function registry.login(jsonb);

create table registry.identities (
  provider text not null check (provider in ('google')),
  subject text not null check (subject <> ''),
  user_id bigint not null references registry.users,
  created_at timestamptz not null default now(),
  primary key (provider, subject),
  unique (user_id, provider)
);

alter table registry.tokens add column expires_at timestamptz;

create or replace function registry.user_of(token text) returns bigint
language sql stable set search_path = registry, public as $$
  select user_id from tokens
  where token_hash = encode(digest(coalesce(token, ''), 'sha256'), 'hex') and revoked_at is null and (expires_at is null or expires_at > now())
$$;

-- A handle for a new person account: the part of the email before "@" reduced to a-z, 0-9 and "-", starting with a letter;
-- a taken one gets a random suffix.
create function registry.handle_for(email text) returns text
language plpgsql volatile set search_path = registry, public as $$
declare base text := regexp_replace(lower(split_part(email, '@', 1)), '[^a-z0-9-]+', '-', 'g'); h text;
begin
  base := regexp_replace(base, '^[^a-z]+', '');
  base := trim(both '-' from left(base, 28));
  if length(base) < 2 then base := 'user'; end if;
  h := base;
  while exists (select 1 from accounts where handle = h) loop
    h := base || '-' || encode(gen_random_bytes(2), 'hex');
  end loop;
  return h;
end $$;

-- The API calls this only after it has verified the provider's signed token; it returns a session token (7 days).
-- A known identity signs in. A new one makes a user and a person account, unless the email already belongs to someone else (409).
create function registry.sign_in(provider text, subject text, email text) returns jsonb
language plpgsql set search_path = registry, public as $$
declare uid bigint; aid bigint; h text; e text := lower(email); t jsonb; tid bigint; raw text := encode(gen_random_bytes(24), 'hex');
begin
  if provider is distinct from 'google' then perform registry.fail('NR422', 'unknown sign-in provider'); end if;
  if coalesce(subject, '') = '' then perform registry.fail('NR422', 'the provider gave no subject'); end if;
  if e !~ '^[^@ ]+@[^@ ]+$' then perform registry.fail('NR422', 'email is not valid'); end if;
  select user_id into uid from identities i where i.provider = sign_in.provider and i.subject = sign_in.subject;
  if uid is null then
    if exists (select 1 from users where users.email = e) then perform registry.fail('NR409', 'email is already registered with another identity'); end if;
    insert into users (email) values (e) returning id into uid;
    insert into identities (provider, subject, user_id) values (sign_in.provider, sign_in.subject, uid);
    h := registry.handle_for(e);
    insert into accounts (handle, kind, name) values (h, 'person', h) returning id into aid;
    insert into memberships values (aid, uid, 'owner');
  end if;
  insert into tokens (user_id, name, token_hash, expires_at) values (uid, 'session', encode(digest(raw, 'sha256'), 'hex'), now() + interval '7 days') returning id into tid;
  return jsonb_build_object('token', raw, 'id', tid, 'account', (select jsonb_build_object('handle', a.handle, 'kind', a.kind)
    from memberships m join accounts a on a.id = m.account_id where m.user_id = uid and a.kind = 'person' order by a.id limit 1));
end $$;
