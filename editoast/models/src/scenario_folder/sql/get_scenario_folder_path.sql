WITH RECURSIVE ancestor AS (
    SELECT id, name, parent_id, 0 AS depth
    FROM scenario_folder
    WHERE id = $1
    UNION ALL
    SELECT scenario_folder.id, scenario_folder.name, scenario_folder.parent_id, ancestor.depth + 1
    FROM scenario_folder
    JOIN ancestor ON scenario_folder.id = ancestor.parent_id
)
SELECT '/' || string_agg(name, '/' ORDER BY depth DESC) || '/' AS path
FROM ancestor
