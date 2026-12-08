local sottomano_rules_path = "@hyprlandRulesPath@"
local sottomano_rules_file = io.open(sottomano_rules_path)
if sottomano_rules_file then
  sottomano_rules_file:close()
  dofile(sottomano_rules_path)
end
