-- RescueMesh AI — Synthetic Public Demonstration Seed Fixtures (002_demo_seed_fixtures.sql)
-- Executed ONLY against the dedicated Demo Oracle Database (DEMO_ORACLE_*).

MERGE INTO ROLES dst
USING (
    SELECT 'role-demo-resident' AS id, 'demo_resident' AS name, 'Public demonstration resident role (sandboxed)' AS description, 1 AS is_demo FROM DUAL
    UNION ALL SELECT 'role-demo-coordinator', 'demo_coordinator', 'Public demonstration coordinator role (sandboxed)', 1 FROM DUAL
    UNION ALL SELECT 'role-demo-administrator', 'demo_administrator', 'Public demonstration administrator role (sandboxed)', 1 FROM DUAL
) src
ON (dst.name = src.name)
WHEN NOT MATCHED THEN
    INSERT (id, name, description, is_demo) VALUES (src.id, src.name, src.description, src.is_demo);

MERGE INTO ORGANISATIONS dst
USING (
    SELECT 'org-demo-template' AS id, 'demo-lower-basin-template' AS slug, 'Lower Basin Synthetic Demo Template' AS name, 'synthetic_demo_template' AS org_type FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, slug, name, org_type) VALUES (src.id, src.slug, src.name, src.org_type);

-- Baseline synthetic demo identities (locked placeholder hash unless DEMO_ACCOUNT_PASSWORD provisioned)
MERGE INTO USERS dst
USING (
    SELECT 'demo-tmpl-res' AS id, 'resident@demo.rescuemesh.ai' AS email, 'Maya Lin (Demo Resident)' AS full_name, 'demo_resident' AS primary_role FROM DUAL
    UNION ALL SELECT 'demo-tmpl-coord', 'coordinator@demo.rescuemesh.ai', 'Elena Rostova (Demo Coordinator)', 'demo_coordinator' FROM DUAL
    UNION ALL SELECT 'demo-tmpl-admin', 'admin@demo.rescuemesh.ai', 'Marcus Vance (Demo Administrator)', 'demo_administrator' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, email, email_verified, password_hash, full_name, primary_role)
    VALUES (src.id, src.email, 1, '!DEMO_ONE_CLICK_ONLY!', src.full_name, src.primary_role);

MERGE INTO DISASTER_EVENTS dst
USING (
    SELECT 'demo-evt-0841' AS id, 'org-demo-template' AS organisation_id, 'DEMO-INC-0841' AS code, 'Synthetic Levee Seepage — Sector 7 Bridge' AS title, 'flood' AS hazard_type, 'Sector 7 — Riverfront' AS sector, 'High' AS severity, 'active' AS status, 1 AS is_synthetic FROM DUAL
    UNION ALL
    SELECT 'demo-evt-0839', 'org-demo-template', 'DEMO-INC-0839', 'Synthetic Substation Surge — Sector 4 East', 'infrastructure', 'Sector 4 — East', 'Advisory', 'monitoring', 1 FROM DUAL
    UNION ALL
    SELECT 'demo-evt-0836', 'org-demo-template', 'DEMO-INC-0836', 'Synthetic Road Washout — Route 19', 'transport', 'Route 19', 'Advisory', 'monitoring', 1 FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, code, title, hazard_type, sector, severity, status, is_synthetic)
    VALUES (src.id, src.organisation_id, src.code, src.title, src.hazard_type, src.sector, src.severity, src.status, src.is_synthetic);

MERGE INTO WEATHER_OBSERVATIONS dst
USING (
    SELECT 'demo-wx-1' AS id, 'org-demo-template' AS organisation_id, 'SYN-RG-701' AS station_code, 'Sector 7 — Riverfront' AS sector, 24.50 AS rainfall_mm_hr, 15.20 AS temperature_c, 28.00 AS wind_kmh, 'NE' AS wind_direction FROM DUAL
    UNION ALL
    SELECT 'demo-wx-2', 'org-demo-template', 'SYN-RG-402', 'Sector 4 — East', 18.00, 15.80, 22.00, 'ENE' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, station_code, sector, rainfall_mm_hr, temperature_c, wind_kmh, wind_direction, observed_at)
    VALUES (src.id, src.organisation_id, src.station_code, src.sector, src.rainfall_mm_hr, src.temperature_c, src.wind_kmh, src.wind_direction, SYSTIMESTAMP);

MERGE INTO RISK_ZONES dst
USING (
    SELECT 'demo-rz-7' AS id, 'org-demo-template' AS organisation_id, 'demo-evt-0841' AS disaster_event_id, 'RZ-DEMO-7' AS zone_code, 'Sector 7 — Riverfront' AS sector, 'Critical' AS severity, '{"type":"Polygon","coordinates":[[[78.46,17.39],[78.49,17.39],[78.49,17.42],[78.46,17.42],[78.46,17.39]]]}' AS geojson_boundary FROM DUAL
    UNION ALL
    SELECT 'demo-rz-4', 'org-demo-template', 'demo-evt-0839', 'RZ-DEMO-4', 'Sector 4 — East', 'High', '{"type":"Polygon","coordinates":[[[78.49,17.38],[78.52,17.38],[78.52,17.41],[78.49,17.41],[78.49,17.38]]]}' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, disaster_event_id, zone_code, sector, severity, geojson_boundary)
    VALUES (src.id, src.organisation_id, src.disaster_event_id, src.zone_code, src.sector, src.severity, src.geojson_boundary);

MERGE INTO SHELTERS dst
USING (
    SELECT 'demo-sh-1' AS id, 'org-demo-template' AS organisation_id, 'DEMO-SH-01' AS code, 'North Ridge High School (Synthetic)' AS name, 'Sector 7' AS sector, 17.414000 AS latitude, 78.482000 AS longitude, 142 AS available_beds, 220 AS total_beds, 'Wheelchair Accessible • Backup Power' AS accessibility_notes, 'Open' AS status FROM DUAL
    UNION ALL
    SELECT 'demo-sh-2', 'org-demo-template', 'DEMO-SH-02', 'Eastbank Community Hub (Synthetic)', 'Sector 4', 17.392000, 78.505000, 88, 120, 'Medical Station • Step-Free', 'Open' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, code, name, sector, latitude, longitude, available_beds, total_beds, accessibility_notes, status)
    VALUES (src.id, src.organisation_id, src.code, src.name, src.sector, src.latitude, src.longitude, src.available_beds, src.total_beds, src.accessibility_notes, src.status);

MERGE INTO RESPONSE_TEAMS dst
USING (
    SELECT 'demo-team-b4' AS id, 'org-demo-template' AS organisation_id, 'SW-B4' AS team_code, 'Swift-Water Unit B4 (Demo)' AS team_name, 'flood_rescue' AS capability, 'ready' AS readiness_status FROM DUAL
    UNION ALL SELECT 'demo-team-a2', 'org-demo-template', 'MED-A2', 'Mobile Medical Unit A2 (Demo)', 'emergency_medical', 'ready' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, team_code, team_name, capability, readiness_status)
    VALUES (src.id, src.organisation_id, src.team_code, src.team_name, src.capability, src.readiness_status);

MERGE INTO EMERGENCY_RESOURCES dst
USING (
    SELECT 'demo-res-pumps' AS id, 'org-demo-template' AS organisation_id, 'PUMP-TRL-01' AS resource_code, 'High-Capacity Flood Pumps' AS resource_type, 6 AS quantity_available, 'Sector 7' AS location_sector, 'available' AS status FROM DUAL
    UNION ALL SELECT 'demo-res-med', 'org-demo-template', 'MED-KIT-04', 'Emergency Triage & Cooling Kits', 24, 'Sector 4', 'available' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, resource_code, resource_type, quantity_available, location_sector, status)
    VALUES (src.id, src.organisation_id, src.resource_code, src.resource_type, src.quantity_available, src.location_sector, src.status);

MERGE INTO EVIDENCE_SOURCES dst
USING (
    SELECT 'demo-src-open-meteo' AS id, 'org-demo-template' AS organisation_id, 'OPEN_METEO' AS source_code, 'synthetic_weather' AS source_type, 0.910 AS trust_weight, 'synthetic://demo/open-meteo' AS source_url, 'synthetic_demo' AS license_type FROM DUAL
    UNION ALL SELECT 'demo-src-usgs-water', 'org-demo-template', 'USGS_WATER', 'synthetic_river_gauge', 0.930, 'synthetic://demo/usgs-water', 'synthetic_demo' FROM DUAL
    UNION ALL SELECT 'demo-src-gdacs', 'org-demo-template', 'GDACS', 'synthetic_disaster_alert', 0.900, 'synthetic://demo/gdacs', 'synthetic_demo' FROM DUAL
    UNION ALL SELECT 'demo-src-noaa-nws', 'org-demo-template', 'NOAA_NWS', 'synthetic_warning_feed', 0.900, 'synthetic://demo/noaa-nws', 'synthetic_demo' FROM DUAL
    UNION ALL SELECT 'demo-src-osm-overpass', 'org-demo-template', 'OSM_OVERPASS', 'synthetic_infrastructure', 0.850, 'synthetic://demo/osm', 'synthetic_demo' FROM DUAL
    UNION ALL SELECT 'demo-src-iot', 'org-demo-template', 'IOT_TELEMETRY', 'synthetic_sensor_stream', 0.920, 'synthetic://demo/iot', 'synthetic_demo' FROM DUAL
) src
ON (dst.organisation_id = src.organisation_id AND dst.source_code = src.source_code)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, source_code, source_type, trust_weight, source_url, license_type)
    VALUES (src.id, src.organisation_id, src.source_code, src.source_type, src.trust_weight, src.source_url, src.license_type);

MERGE INTO SCHEMA_MIGRATIONS dst
USING (
    SELECT '001_demo_schema' AS version, 'oracle-demo-v1' AS checksum FROM DUAL
    UNION ALL SELECT '002_demo_seed_fixtures', 'oracle-demo-seed-v1' FROM DUAL
) src
ON (dst.version = src.version)
WHEN NOT MATCHED THEN
    INSERT (version, checksum) VALUES (src.version, src.checksum);

COMMIT;
