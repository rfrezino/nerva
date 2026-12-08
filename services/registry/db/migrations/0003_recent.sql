-- The newest published versions of contracts and packages, for the home page.
create function registry.recent() returns jsonb
language sql stable set search_path = registry, public as $$
  select coalesce(jsonb_agg(jsonb_build_object('kind', kind, 'owner', owner, 'name', name, 'version', version,
                                               'description', description, 'created_at', created_at) order by created_at desc, id), '[]')
  from (
    (select 'contract' as kind, a.handle as owner, c.name, v.version, v.description, v.created_at, v.id
       from contract_versions v join contracts c on c.id = v.contract_id join accounts a on a.id = c.account_id)
    union all
    (select 'package', a.handle, p.name, v.version, v.description, v.created_at, v.id
       from package_versions v join packages p on p.id = v.package_id join accounts a on a.id = p.account_id)
    order by created_at desc limit 20
  ) newest
$$;
