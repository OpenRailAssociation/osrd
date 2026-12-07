-- This file should undo anything in `up.sql`
UPDATE stdcm_search_environment
SET forced_op_stops =
    (
        SELECT jsonb_agg
            (
                CASE elem->>'stop_type'
                    WHEN 'INFRA_FORCED_STOP' THEN jsonb_set(elem, '{stop_type}', '"GENERAL_STOP"'::jsonb)
                    WHEN 'INFRA_OVERTAKE_STOP' THEN jsonb_set(elem, '{stop_type}', '"OVERTAKE"'::jsonb)
                    ELSE elem
                END
            )
        FROM jsonb_array_elements(forced_op_stops) elem
    )
WHERE forced_op_stops IS NOT NULL and forced_op_stops != '[]'::jsonb;
