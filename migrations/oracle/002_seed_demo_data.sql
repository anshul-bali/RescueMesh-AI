-- RescueMesh AI — Roles, Granular Permissions, and Default Synthetic Organisation Seed (002_seed_demo_data.sql)

MERGE INTO ROLES dst
USING (
    SELECT 'role-resident' AS id, 'resident' AS name, 'Resident preparedness and emergency assistance portal user' AS description, 0 AS is_demo FROM DUAL
    UNION ALL SELECT 'role-coordinator', 'coordinator', 'Emergency operations coordinator with human-in-the-loop dispatch approval', 0 FROM DUAL
    UNION ALL SELECT 'role-administrator', 'administrator', 'Platform administrator for RBAC, security audit logs, and telemetry', 0 FROM DUAL
    UNION ALL SELECT 'role-demo-resident', 'demo_resident', 'Synthetic demonstration resident role', 1 FROM DUAL
    UNION ALL SELECT 'role-demo-coordinator', 'demo_coordinator', 'Synthetic demonstration coordinator role', 1 FROM DUAL
    UNION ALL SELECT 'role-demo-administrator', 'demo_administrator', 'Synthetic demonstration administrator role', 1 FROM DUAL
) src
ON (dst.name = src.name)
WHEN NOT MATCHED THEN
    INSERT (id, name, description, is_demo) VALUES (src.id, src.name, src.description, src.is_demo);

MERGE INTO PERMISSIONS dst
USING (
    SELECT 'perm-warnings-read' AS id, 'warnings:read' AS code, 'Read location alerts and shelter availability' AS description FROM DUAL
    UNION ALL SELECT 'perm-assist-create', 'assistance:create', 'Submit emergency assistance requests' FROM DUAL
    UNION ALL SELECT 'perm-profile-own', 'profile:manage_own', 'Read and update own encrypted resident profile' FROM DUAL
    UNION ALL SELECT 'perm-incidents-read', 'incidents:read', 'Inspect active disaster incidents and sensor telemetry' FROM DUAL
    UNION ALL SELECT 'perm-proposals-decide', 'proposals:decide', 'Approve or reject AI coordination task proposals' FROM DUAL
    UNION ALL SELECT 'perm-org-members-manage', 'organisation:manage_members', 'Manage organisation members and role bindings' FROM DUAL
    UNION ALL SELECT 'perm-audit-read', 'audit:read', 'Read security and operational audit logs' FROM DUAL
) src
ON (dst.code = src.code)
WHEN NOT MATCHED THEN
    INSERT (id, code, description) VALUES (src.id, src.code, src.description);

MERGE INTO ORGANISATIONS dst
USING (
    SELECT 'org-lower-basin' AS id, 'lower-basin-ops' AS slug, 'Lower Basin Emergency Operations' AS name, 'regional_agency' AS org_type FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, slug, name, org_type) VALUES (src.id, src.slug, src.name, src.org_type);

MERGE INTO DISASTER_EVENTS dst
USING (
    SELECT 'evt-inc-0841' AS id, 'org-lower-basin' AS organisation_id, 'INC-0841' AS code, 'Levee Seepage — Sector 7 Bridge' AS title, 'flood' AS hazard_type, 'Sector 7 — Riverfront' AS sector, 'Critical' AS severity, 'active' AS status, 1 AS is_synthetic FROM DUAL
    UNION ALL
    SELECT 'evt-inc-0839', 'org-lower-basin', 'INC-0839', 'Substation Flooding — Sector 4 East', 'infrastructure', 'Sector 4 — East', 'High', 'active', 1 FROM DUAL
    UNION ALL
    SELECT 'evt-inc-0836', 'org-lower-basin', 'INC-0836', 'Access Road Washout — Route 19', 'transport', 'Lower Basin (All Sectors)', 'Advisory', 'monitoring', 1 FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, code, title, hazard_type, sector, severity, status, is_synthetic)
    VALUES (src.id, src.organisation_id, src.code, src.title, src.hazard_type, src.sector, src.severity, src.status, src.is_synthetic);

MERGE INTO SHELTERS dst
USING (
    SELECT 'shl-01' AS id, 'org-lower-basin' AS organisation_id, 'SHL-01' AS code, 'Northside Community Hall' AS name, 'Sector 7' AS sector, 17.406500 AS latitude, 78.477200 AS longitude, 142 AS available_beds, 220 AS total_beds, 'Accessible' AS accessibility_notes, 'Open' AS status FROM DUAL
    UNION ALL
    SELECT 'shl-02', 'org-lower-basin', 'SHL-02', 'Eastside Civic Centre', 'Sector 4', 17.392100, 78.510400, 120, 120, 'Backup power', 'Open' FROM DUAL
) src
ON (dst.id = src.id)
WHEN NOT MATCHED THEN
    INSERT (id, organisation_id, code, name, sector, latitude, longitude, available_beds, total_beds, accessibility_notes, status)
    VALUES (src.id, src.organisation_id, src.code, src.name, src.sector, src.latitude, src.longitude, src.available_beds, src.total_beds, src.accessibility_notes, src.status);

MERGE INTO SCHEMA_MIGRATIONS dst
USING (
    SELECT '001_initial_schema' AS version, 'oracle-v1' AS checksum FROM DUAL
    UNION ALL SELECT '002_seed_demo_data', 'oracle-v1' FROM DUAL
) src
ON (dst.version = src.version)
WHEN NOT MATCHED THEN
    INSERT (version, checksum) VALUES (src.version, src.checksum);

COMMIT;
