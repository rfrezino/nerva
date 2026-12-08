create extension if not exists pgcrypto;
create schema if not exists registry;

create table registry.accounts (
  id bigserial primary key,
  handle text not null unique check (handle ~ '^[a-z][a-z0-9-]{1,38}$'),
  kind text not null check (kind in ('person', 'organization')),
  name text not null,
  verified boolean not null default false, -- settable only by SQL
  created_at timestamptz not null default now()
);

create table registry.users (
  id bigserial primary key,
  email text not null unique,
  password_hash text not null,
  created_at timestamptz not null default now()
);

create table registry.memberships (
  account_id bigint not null references registry.accounts,
  user_id bigint not null references registry.users,
  role text not null check (role in ('owner', 'publisher', 'member')),
  primary key (account_id, user_id)
);

create table registry.tokens (
  id bigserial primary key,
  user_id bigint not null references registry.users,
  name text not null,
  token_hash text not null unique,
  created_at timestamptz not null default now(),
  revoked_at timestamptz
);

create table registry.contracts (
  id bigserial primary key,
  account_id bigint not null references registry.accounts,
  name text not null,
  unique (account_id, name)
);

create table registry.contract_versions (
  id bigserial primary key,
  contract_id bigint not null references registry.contracts,
  version text not null check (version ~ '^[0-9]+(\.[0-9]+){0,2}$'),
  version_key int[] not null,
  description text not null default '',
  files jsonb not null,
  published_by bigint not null references registry.users,
  created_at timestamptz not null default now(),
  unique (contract_id, version)
);

create table registry.packages (
  id bigserial primary key,
  account_id bigint not null references registry.accounts,
  name text not null,
  unique (account_id, name)
);

create table registry.package_versions (
  id bigserial primary key,
  package_id bigint not null references registry.packages,
  version text not null check (version ~ '^[0-9]+(\.[0-9]+){0,2}$'),
  version_key int[] not null,
  description text not null default '',
  files jsonb not null,
  published_by bigint not null references registry.users,
  created_at timestamptz not null default now(),
  unique (package_id, version)
);

-- Claimed only: nothing in this prototype runs the conformance suite, so no row is ever 'verified'.
create table registry.satisfies (
  package_version_id bigint not null references registry.package_versions,
  contract_version_id bigint not null references registry.contract_versions,
  status text not null default 'claimed',
  primary key (package_version_id, contract_version_id)
);

create function registry.forbid_change() returns trigger language plpgsql as $$
begin
  raise exception using errcode = 'NR409', message = 'published versions are immutable';
end $$;

create trigger contract_versions_immutable before update or delete on registry.contract_versions
  for each row execute function registry.forbid_change();
create trigger package_versions_immutable before update or delete on registry.package_versions
  for each row execute function registry.forbid_change();
create trigger satisfies_immutable before update or delete on registry.satisfies
  for each row execute function registry.forbid_change();
