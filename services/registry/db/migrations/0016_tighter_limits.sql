-- A free host has little headroom: every limit of 0010 drops to 10%, rounded up so none reaches zero.
update registry.limit_rules set max = ceil(max / 10.0);
-- Except new users: 2 an hour would turn away a team trying the registry.
update registry.limit_rules set max = 10 where name = 'new_accounts';
