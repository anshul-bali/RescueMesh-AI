-- RescueMesh AI — Idempotent Synthetic Demo Seed (002_seed_demo_data.sql)

MERGE INTO rm_incidents dst
USING (
    SELECT 'INC-0841' AS id,
           'Levee Seepage — Sector 7 Bridge' AS title,
           'Sector 7 — Riverfront' AS sector,
           'Critical' AS severity,
           'Swift-Water B4' AS assigned_team,
           'Verified (94%)' AS verification_label,
           94 AS confidence_pct,
           4.82 AS water_level_m,
           38 AS rainfall_mm_hr,
           'Confirmed by River Gauge #RG-402 and Field Unit B4 visual check at 02:08 UTC. AI confidence: 94%.' AS evidence_summary
    FROM DUAL
    UNION ALL
    SELECT 'INC-0839',
           'Substation Flooding — Sector 4 East',
           'Sector 4 — East',
           'High',
           'Grid Crew E2',
           'Verified (89%)',
           89,
           3.45,
           31,
           'Telemetry from Substation Meter #SM-112 and Basin Radar Sweep. AI confidence: 89%.'
    FROM DUAL
    UNION ALL
    SELECT 'INC-0836',
           'Access Road Washout — Route 19',
           'Lower Basin (All Sectors)',
           'Advisory',
           'Transport Unit T1',
           'Pending Check',
           76,
           2.10,
           24,
           'Reported by Transport Unit T1 en route to Sector 7. Verification Agent check queued.'
    FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, title, sector, severity, assigned_team, verification_label, confidence_pct, water_level_m, rainfall_mm_hr, evidence_summary, is_demo)
    VALUES (src.id, src.title, src.sector, src.severity, src.assigned_team, src.verification_label, src.confidence_pct, src.water_level_m, src.rainfall_mm_hr, src.evidence_summary, 1);

MERGE INTO rm_shelters dst
USING (
    SELECT 'SHL-01' AS id, 'Northside Community Hall' AS name, 'Sector 7' AS sector, 1.4 AS distance_km, 142 AS available_beds, 220 AS total_beds, 'Accessible' AS accessibility, 'Open' AS status FROM DUAL
    UNION ALL
    SELECT 'SHL-02', 'Eastside Civic Centre', 'Sector 4', 2.8, 120, 120, 'Backup power', 'Open' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, name, sector, distance_km, available_beds, total_beds, accessibility, status)
    VALUES (src.id, src.name, src.sector, src.distance_km, src.available_beds, src.total_beds, src.accessibility, src.status);

MERGE INTO rm_agent_proposals dst
USING (
    SELECT 'PROP-409' AS id,
           'INC-0841' AS incident_id,
           'Deploy Swift-Water Unit B4' AS title,
           'Coordination Agent • 92% confidence' AS agent_label,
           92 AS confidence_pct,
           'Urgent' AS urgency,
           'Pre-position rescue boat to Sector 7 Bridge prior to projected peak inflow at 03:30 UTC. Evidence: #RG-402.' AS description,
           'Approve Dispatch' AS action_label
    FROM DUAL
    UNION ALL
    SELECT 'PROP-410',
           'INC-0841',
           'Open Eastside Shelter',
           'Preparedness Agent • 88% confidence',
           88,
           'High',
           'Northside shelter is at 78% occupancy. Activate 120 backup beds at Eastside Civic Hall.',
           'Approve Activation'
    FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, incident_id, title, agent_label, confidence_pct, urgency, description, action_label, status)
    VALUES (src.id, src.incident_id, src.title, src.agent_label, src.confidence_pct, src.urgency, src.description, src.action_label, 'pending');

COMMIT;
