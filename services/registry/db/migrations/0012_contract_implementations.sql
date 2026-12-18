-- Contract cards show how many packages claim to satisfy them (list_items adds `implementations` for contracts).
create or replace function registry.list_items(kind text, h text) returns jsonb
language plpgsql stable set search_path = registry, public as $$
declare res jsonb;
begin
  perform registry.check_kind(kind);
  if not exists (select 1 from accounts where handle = h) then perform registry.fail('NR404', 'no account ' || h); end if;
  execute format($q$
    select coalesce(jsonb_agg(jsonb_build_object('name', i.name,
             'latest', (select v.version from %2$I v where v.%3$I = i.id and not exists (select 1 from withdrawals y where y.kind = $2 and y.version_id = v.id) order by (v.version !~ '-') desc, v.version_key desc limit 1),
             'versions', (select count(*) from %2$I v where v.%3$I = i.id)) || %4$s order by i.name), '[]')
    from %1$I i join accounts a on a.id = i.account_id where a.handle = $1 $q$,
    kind || 's', kind || '_versions', kind || '_id',
    -- a contract card also says how many packages claim to satisfy any version of it
    case when kind = 'contract' then $e$jsonb_build_object('implementations', (select count(distinct pv.package_id)
        from satisfies s join contract_versions cv on cv.id = s.contract_version_id
        join package_versions pv on pv.id = s.package_version_id where cv.contract_id = i.id))$e$ else $e$'{}'::jsonb$e$ end) into res using h, rtrim(kind);
  return res;
end $$;
