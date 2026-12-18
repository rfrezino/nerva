-- Run after the migrations. Everything happens in one transaction that is rolled back, so it leaves no data.
begin;
do $$
declare
  a jsonb; b jsonb; ta text; tb text; r jsonb; v text;
  files jsonb := '[{"path":"domain/x.nrv","content":"contract X {}"}]';
begin
  a := registry.sign_in('google', 'sub-alice', 'alice@x.io');
  ta := a ->> 'token';
  b := registry.sign_in('google', 'sub-bob', 'bob@x.io');
  tb := b ->> 'token';
  assert a -> 'account' ->> 'handle' = 'alice', 'the handle comes from the email';
  assert registry.me(ta) -> 'accounts' -> 0 ->> 'role' = 'owner', 'a new identity makes an owner';
  assert registry.sign_in('google', 'sub-alice', 'alice@x.io') ->> 'token' <> ta, 'the same identity signs in again with a new token';
  assert jsonb_array_length(registry.me(ta) -> 'accounts') = 1, 'signing in again makes no second account';
  assert registry.sign_in('google', 'sub-alice', 'changed@x.io') ? 'token', 'a changed email does not break sign-in (the subject is the identity)';
  assert registry.sign_in('google', 'sub-carol', 'alice@y.io') -> 'account' ->> 'handle' ~ '^alice-[0-9a-f]{4}$', 'a taken handle gets a suffix';
  assert registry.sign_in('google', 'sub-dave', '1+x@z.io') -> 'account' ->> 'handle' = 'user', 'a handle that is too short falls back';

  -- failures carry NR codes
  begin perform registry.sign_in('google', 'sub-other', 'alice@x.io'); assert false; exception when sqlstate 'NR409' then null; end;
  begin perform registry.sign_in('github', 'x', 'g@x.io'); assert false; exception when sqlstate 'NR422' then null; end;
  begin perform registry.sign_in('google', '', 'g@x.io'); assert false; exception when sqlstate 'NR422' then null; end;
  begin perform registry.sign_in('google', 'sub-g', 'not an email'); assert false; exception when sqlstate 'NR422' then null; end;
  begin perform registry.me(''); assert false; exception when sqlstate 'NR401' then null; end;
  update registry.tokens set expires_at = now() - interval '1 second' where token_hash = encode(digest(ta, 'sha256'), 'hex');
  begin perform registry.me(ta); assert false; exception when sqlstate 'NR401' then null; end;
  ta := registry.sign_in('google', 'sub-alice', 'alice@x.io') ->> 'token';

  -- role denial: bob cannot publish into alice's namespace
  begin perform registry.publish(tb, 'contract', 'alice', 'ledger', jsonb_build_object('version', '1', 'files', files)); assert false; exception when sqlstate 'NR403' then null; end;
  begin perform registry.publish('', 'contract', 'alice', 'ledger', jsonb_build_object('version', '1', 'files', files)); assert false; exception when sqlstate 'NR401' then null; end;

  -- publish, duplicate, bad version, bad path
  r := registry.publish(ta, 'contract', 'alice', 'ledger', jsonb_build_object('version', '1', 'description', 'd', 'files', files));
  assert r ->> 'version' = '1', 'publish contract';
  begin perform registry.publish(ta, 'contract', 'alice', 'ledger', jsonb_build_object('version', '1', 'files', files)); assert false; exception when sqlstate 'NR409' then null; end;
  begin perform registry.publish(ta, 'contract', 'alice', 'ledger', jsonb_build_object('version', 'v2', 'files', files)); assert false; exception when sqlstate 'NR422' then null; end;
  begin perform registry.publish(ta, 'contract', 'alice', 'ledger', jsonb_build_object('version', '2', 'files', '[{"path":"../x.nrv","content":""}]'::jsonb)); assert false; exception when sqlstate 'NR422' then null; end;

  -- satisfies must exist
  begin perform registry.publish(ta, 'package', 'alice', 'pg', jsonb_build_object('version', '1', 'files', files, 'satisfies', jsonb_build_array('alice.nope@1'))); assert false; exception when sqlstate 'NR422' then null; end;
  perform registry.publish(ta, 'package', 'alice', 'pg', jsonb_build_object('version', '1.0', 'files', files, 'satisfies', jsonb_build_array('alice.ledger@1')));
  assert registry.get_version('package', 'alice', 'pg', '1.0') -> 'satisfies' -> 0 ->> 'status' = 'claimed', 'claimed status';
  assert registry.get_item('contract', 'alice', 'ledger') -> 'satisfied_by' -> 0 ->> 'name' = 'pg', 'satisfied_by lists the package';
  perform registry.publish(ta, 'contract', 'alice', 'ledger', jsonb_build_object('version', '1.10', 'files', files));
  perform registry.publish(ta, 'contract', 'alice', 'ledger', jsonb_build_object('version', '1.9', 'files', files));
  assert registry.list_items('contract', 'alice') -> 0 ->> 'latest' = '1.10', 'versions order numerically';

  -- pre-release versions: semver order, rejected forms, never "latest" while a stable release exists
  foreach v in array array['1.0.0-rc.1', '1.0.0-beta.11', '1.0.0-alpha', '1.0.0-beta.2', '1.0.0-alpha.1', '1.0.0-beta', '0.9.0'] loop
    perform registry.publish(ta, 'contract', 'alice', 'pre', jsonb_build_object('version', v, 'files', files));
  end loop;
  assert (select x ->> 'latest' from jsonb_array_elements(registry.list_items('contract', 'alice')) x where x ->> 'name' = 'pre') = '0.9.0', 'a pre-release of 1.0.0 is not latest while 0.9.0 is the only stable';
  perform registry.publish(ta, 'contract', 'alice', 'pre', jsonb_build_object('version', '1.0.0', 'files', files));
  assert (select x ->> 'latest' from jsonb_array_elements(registry.list_items('contract', 'alice')) x where x ->> 'name' = 'pre') = '1.0.0', 'the release is latest';
  assert (select jsonb_agg(x) from jsonb_array_elements_text(registry.get_item('contract', 'alice', 'pre') -> 'versions') x)
       = '["1.0.0", "1.0.0-rc.1", "1.0.0-beta.11", "1.0.0-beta.2", "1.0.0-beta", "1.0.0-alpha.1", "1.0.0-alpha", "0.9.0"]'::jsonb, 'semver precedence';
  foreach v in array array['1.2-rc.1', '1.0.0+build', '1.0.0-', '1.0.0-01', '1.0.0-a..b', '1.0.0-a_b'] loop
    begin perform registry.publish(ta, 'contract', 'alice', 'pre', jsonb_build_object('version', v, 'files', files)); assert false, v; exception when sqlstate 'NR422' then null; end;
  end loop;
  perform registry.publish(ta, 'contract', 'alice', 'onlypre', jsonb_build_object('version', '1.0.0-rc.1', 'files', files));
  assert (select x ->> 'latest' from jsonb_array_elements(registry.list_items('contract', 'alice')) x where x ->> 'name' = 'onlypre') = '1.0.0-rc.1', 'with no stable release the highest pre-release is latest';

  -- archives, requirements, per-user download counting
  r := registry.publish(ta, 'package', 'alice', 'arch', jsonb_build_object('version', '1.0.0', 'files', files, 'archive', '1f8b0800ff00',
        'dependencies', jsonb_build_array('alice.pg@^1.0,<2')));
  assert registry.get_version('package', 'alice', 'arch', '1.0.0') ->> 'has_archive' = 'true', 'has_archive';
  assert registry.get_version('package', 'alice', 'arch', '1.0.0') ->> 'archive_sha256' = encode(sha256('\x1f8b0800ff00'::bytea), 'hex'), 'archive sha';
  assert registry.get_version('package', 'alice', 'arch', '1.0.0') -> 'dependencies' ->> 0 = 'alice.pg@^1.0,<2', 'range requirement returned';
  assert registry.get_version('package', 'alice', 'pg', '1.0') ->> 'has_archive' = 'false', 'no archive';
  assert registry.archive('', 'package', 'alice', 'arch', '1.0.0') = '1f8b0800ff00', 'anonymous gets the bytes';
  assert (registry.get_version('package', 'alice', 'arch', '1.0.0') ->> 'downloads')::int = 0, 'anonymous is not counted';
  perform registry.archive(ta, 'package', 'alice', 'arch', '1.0.0');
  perform registry.archive(ta, 'package', 'alice', 'arch', '1.0.0');
  assert (registry.get_version('package', 'alice', 'arch', '1.0.0') ->> 'downloads')::int = 1, 'same user counts once';
  perform registry.archive(tb, 'package', 'alice', 'arch', '1.0.0');
  assert (registry.get_version('package', 'alice', 'arch', '1.0.0') ->> 'downloads')::int = 2, 'second user counts';
  begin perform registry.archive(ta, 'package', 'alice', 'pg', '1.0'); assert false; exception when sqlstate 'NR404' then null; end;
  begin perform registry.archive(ta, 'package', 'alice', 'arch', '9'); assert false; exception when sqlstate 'NR404' then null; end;
  perform registry.publish(ta, 'package', 'alice', 'impl', jsonb_build_object('version', '1', 'files', files, 'dependencies', jsonb_build_array('alice.ledger@1')));
  assert registry.get_version('package', 'alice', 'impl', '1') -> 'dependencies' ->> 0 = 'alice.ledger@1', 'a package may depend on a contract';
  assert (select (x ->> 'implementations')::int from jsonb_array_elements(registry.list_items('contract', 'alice')) x where x ->> 'name' = 'ledger') = 1, 'contracts count their implementations';
  begin perform registry.publish(ta, 'package', 'alice', 'bad', jsonb_build_object('version', '1', 'files', files, 'dependencies', jsonb_build_array('alice.nope@1'))); assert false; exception when sqlstate 'NR422' then null; end;
  begin perform registry.publish(ta, 'package', 'alice', 'bad', jsonb_build_object('version', '1', 'files', files, 'archive', 'xyz')); assert false; exception when sqlstate 'NR422' then null; end;

  -- immutability trigger
  begin update registry.contract_versions set description = 'x'; assert false; exception when sqlstate 'NR409' then null; end;
  begin delete from registry.package_versions; assert false; exception when sqlstate 'NR409' then null; end;

  -- search and public read
  assert jsonb_array_length(registry.search('LEDG') -> 'contracts') = 1, 'search is case-insensitive';
  assert jsonb_array_length(registry.search('pg') -> 'packages') = 1, 'search packages';
  begin perform registry.search('a b'); assert false; exception when sqlstate 'NR400' then null; end;
  assert not (registry.get_account('', 'alice') ? 'members'), 'anonymous sees no members';
  assert registry.get_account(ta, 'alice') ? 'members', 'a member sees members';

  -- organizations, members, last owner, tokens
  perform registry.create_org(ta, '{"handle":"acme","name":"Acme Inc"}');
  perform registry.put_member(ta, 'acme', '{"email":"bob@x.io","role":"publisher"}');
  perform registry.publish(tb, 'contract', 'acme', 'billing', jsonb_build_object('version', '1', 'files', files));
  begin perform registry.put_member(tb, 'acme', '{"email":"bob@x.io","role":"owner"}'); assert false; exception when sqlstate 'NR403' then null; end;
  begin perform registry.remove_member(ta, 'acme', 'alice@x.io'); assert false; exception when sqlstate 'NR409' then null; end;
  perform registry.remove_member(ta, 'acme', 'bob@x.io');
  begin perform registry.publish(tb, 'contract', 'acme', 'billing', jsonb_build_object('version', '2', 'files', files)); assert false; exception when sqlstate 'NR403' then null; end;
  r := registry.create_token(ta, '{"name":"ci"}');
  perform registry.me(r ->> 'token');
  perform registry.revoke_token(ta, r ->> 'id');
  begin perform registry.me(r ->> 'token'); assert false; exception when sqlstate 'NR401' then null; end;

  -- limits: a rate refuses past its maximum with NR429 and says which; the unprefixed functions are unlimited
  update registry.limit_rules set max = 2 where name = 'search';
  perform registry.api_search('led'); perform registry.api_search('led');
  begin perform registry.api_search('led'); assert false; exception when sqlstate 'NR429' then null; end;
  begin perform registry.api_search('led'); assert false; exception when others then assert sqlerrm like 'limit reached: at most 2 searches%per hour; try again in % seconds', sqlerrm; end;
  perform registry.search('led'); perform registry.search('led'); perform registry.search('led');
  update registry.limit_rules set max = 1 where name = 'download_anonymous';
  perform registry.take('download_anonymous', '');
  begin perform registry.take('download_anonymous', ''); assert false; exception when sqlstate 'NR429' then null; end;
  update registry.limit_rules set max = 1 where name = 'publish';
  perform registry.api_publish(ta, 'contract', 'alice', 'limited', jsonb_build_object('version', '1', 'files', files));
  begin perform registry.api_publish(ta, 'contract', 'alice', 'limited', jsonb_build_object('version', '2', 'files', files)); assert false; exception when sqlstate 'NR429' then null; end;
  perform registry.api_publish(tb, 'contract', 'bob', 'mine', jsonb_build_object('version', '1', 'files', files)); -- another user has their own counter
  update registry.limit_rules set max = 20 where name = 'publish';

  -- limits: sizes and counts
  update registry.limit_rules set max = 10 where name = 'version_bytes';
  begin perform registry.api_publish(ta, 'contract', 'alice', 'big', jsonb_build_object('version', '1', 'files', files)); assert false; exception when sqlstate 'NR413' then null; end;
  update registry.limit_rules set max = 2097152 where name = 'version_bytes';
  update registry.limit_rules set max = 100 where name = 'account_bytes';
  begin perform registry.api_publish(ta, 'contract', 'alice', 'big', jsonb_build_object('version', '1', 'files', files)); assert false; exception when sqlstate 'NR413' then null; end;
  update registry.limit_rules set max = 52428800 where name = 'account_bytes';
  update registry.limit_rules set max = 1 where name = 'items_per_account';
  begin perform registry.api_publish(ta, 'contract', 'alice', 'one-too-many', jsonb_build_object('version', '1', 'files', files)); assert false; exception when sqlstate 'NR403' then null; end;
  perform registry.api_publish(ta, 'contract', 'alice', 'limited', jsonb_build_object('version', '3', 'files', files)); -- a new version of an existing item is not a new item
  update registry.limit_rules set max = 100 where name = 'items_per_account';
  perform registry.api_create_token(ta, '{"name":"first"}');
  update registry.limit_rules set max = 1 where name = 'active_tokens';
  begin perform registry.api_create_token(ta, '{"name":"one-more"}'); assert false; exception when sqlstate 'NR403' then null; end;
  update registry.limit_rules set max = 1 where name = 'orgs_per_user';
  begin perform registry.api_create_org(ta, '{"handle":"second-org","name":"Second"}'); assert false; exception when sqlstate 'NR403' then null; end;
  assert jsonb_array_length(registry.limits()) = (select count(*) from registry.limit_rules), 'limits() lists every rule';
  assert registry.limits() -> 0 ? 'per_seconds', 'rates come first';

  -- local mode: no limits, and a request without a token acts as the local user (but a wrong token is still refused)
  perform set_config('registry.local_mode', 'on', true);
  perform registry.sign_in('google', 'local-dev', 'local@localhost');
  assert registry.me('') ->> 'email' = 'local@localhost', 'no token acts as the local user';
  begin perform registry.me('wrong'); assert false; exception when sqlstate 'NR401' then null; end;
  update registry.limit_rules set max = 1 where name = 'search';
  perform registry.api_search('x'); perform registry.api_search('x'); perform registry.api_search('x');
  assert registry.quota('version_bytes') > 1000000000, 'quotas are lifted';
  perform registry.api_publish('', 'contract', 'local', 'tryout', jsonb_build_object('version', '1', 'files', files));
  perform set_config('registry.local_mode', 'off', true);
  begin perform registry.me(''); assert false; exception when sqlstate 'NR401' then null; end;

  -- blueprints: flagged at first publish, ARCHITECTURE.md and BLUEPRINT.json allowed, the flag cannot change
  perform registry.publish(ta, 'package', 'alice', 'site', jsonb_build_object('version', '1', 'blueprint', true,
    'files', '[{"path":"nerva.toml","content":""},{"path":"ARCHITECTURE.md","content":"# a"},{"path":"BLUEPRINT.json","content":"{}"}]'::jsonb));
  assert (registry.get_item('package', 'alice', 'site') ->> 'blueprint')::boolean, 'item detail says blueprint';
  assert (select (x ->> 'blueprint')::boolean from jsonb_array_elements(registry.list_items('package', 'alice')) x where x ->> 'name' = 'site'), 'list says blueprint';
  perform registry.publish(ta, 'package', 'alice', 'plainpkg', jsonb_build_object('version', '1', 'files', files));
  assert not (registry.get_item('package', 'alice', 'plainpkg') ->> 'blueprint')::boolean, 'a plain package is not a blueprint';
  begin perform registry.publish(ta, 'package', 'alice', 'site', jsonb_build_object('version', '2', 'files', files)); assert false; exception when sqlstate 'NR409' then null; end;
  begin perform registry.publish(ta, 'package', 'alice', 'plainpkg', jsonb_build_object('version', '2', 'blueprint', true, 'files', '[{"path":"ARCHITECTURE.md","content":"#"}]'::jsonb)); assert false; exception when sqlstate 'NR409' then null; end;
  begin perform registry.publish(ta, 'package', 'alice', 'nobp', jsonb_build_object('version', '1', 'blueprint', true, 'files', files)); assert false; exception when sqlstate 'NR422' then null; end;
  begin perform registry.publish(ta, 'package', 'alice', 'notes', jsonb_build_object('version', '1', 'files', '[{"path":"NOTES.md","content":""}]'::jsonb)); assert false; exception when sqlstate 'NR422' then null; end;
end $$;
rollback;
select 'sql tests passed';
