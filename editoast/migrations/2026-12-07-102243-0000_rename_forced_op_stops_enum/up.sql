-- Your SQL goes here
UPDATE stdcm_search_environment
SET forced_op_stops =
    (
        SELECT jsonb_agg
            (
                CASE elem->>'stop_type'
                    WHEN 'GENERAL_STOP' THEN jsonb_set(elem, '{stop_type}', '"INFRA_FORCED_STOP"'::jsonb)
                    WHEN 'OVERTAKE' THEN jsonb_set(elem, '{stop_type}', '"INFRA_OVERTAKE_STOP"'::jsonb)
                    ELSE elem
                END
            )
        FROM jsonb_array_elements(forced_op_stops) elem
    )
WHERE forced_op_stops IS NOT NULL and forced_op_stops != '[]'::jsonb;
