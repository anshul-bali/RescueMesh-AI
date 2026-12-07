import type { IncidentRecord, ProposalRecord } from '../lib/api';

export const STITCH_MAP_PREVIEW_URL =
  'https://lh3.googleusercontent.com/aida/ALJJyrDHAo3d0crpkqA0QsLKDoWw1LzxVEkCCfJVrkle9Pgy--hWsDc9Mdi29GA9APA8X1oxTV--BuNKMV8aPFgIOQ-zMEPBUkrrkF3tfkpa1dGU-I1PG960k2ngJytAeHZFQ8qLPFCXpyCD18Ln98kUXGVCg2go2wgH45VoT1ZNVo4t2M0CR0b5fb7ukzIcvdhG-JMyavfNCWY9ormb121y5Jyj0NeFcMBIvfzB1gRTFr4tEJ-4yM5De9LsPj1tP2Magw';

export const STITCH_LOWER_BASIN_MAP_URL =
  'https://lh3.googleusercontent.com/aida/ALJJyrCrsREhmqM-N6AUs1bPszJPenwRDdJ8bAOXxMLq3EwCjQjzCN2yGsb3TNkqDIl6T-o2_-lXQ-hP9mS3XPmzmL9tDWAvCodtdFY0tNlkqLpfIS9vbGobo6pc3UeUwbCkcfyeYCb_9xOj-p6eh9tIfQ4ITv_5VCKna5zehm3ONcQSVevcnKgDFLCtYe0ePuCdJ-EYHKncXasbaxy9aH6fhZCM6z8LrTRzDTp6KtIhVcBJZ83lpIuiiG9A1BVd8o-dPA';

export const DEMO_TIMESTAMP_UTC = '2026-12-07 02:10 UTC';

export const DEMO_INCIDENTS: IncidentRecord[] = [
  {
    id: 'INC-0841',
    title: 'Levee Seepage — Sector 7 Bridge',
    sector: 'Sector 7 — Riverfront',
    severity: 'Critical',
    assigned_team: 'Swift-Water B4',
    verification_label: 'Verified (94%)',
    confidence_pct: 94,
    water_level_m: 4.82,
    rainfall_mm_hr: 38,
    evidence_summary: 'Confirmed by River Gauge #RG-402 and Field Unit B4 visual check at 02:08 UTC. AI confidence: 94%.',
  },
  {
    id: 'INC-0839',
    title: 'Substation Flooding — Sector 4 East',
    sector: 'Sector 4 — East',
    severity: 'High',
    assigned_team: 'Grid Crew E2',
    verification_label: 'Verified (89%)',
    confidence_pct: 89,
    water_level_m: 3.45,
    rainfall_mm_hr: 31,
    evidence_summary: 'Telemetry from Substation Meter #SM-112 and Basin Radar Sweep. AI confidence: 89%.',
  },
  {
    id: 'INC-0836',
    title: 'Access Road Washout — Route 19',
    sector: 'Lower Basin (All Sectors)',
    severity: 'Advisory',
    assigned_team: 'Transport Unit T1',
    verification_label: 'Pending Check',
    confidence_pct: 76,
    water_level_m: 2.1,
    rainfall_mm_hr: 24,
    evidence_summary: 'Reported by Transport Unit T1 en route to Sector 7. Verification Agent check queued.',
  },
];

export const DEMO_PROPOSALS: ProposalRecord[] = [
  {
    id: 'PROP-409',
    title: 'Deploy Swift-Water Unit B4',
    agent: 'Coordination Agent • 92% confidence',
    confidence_pct: 92,
    urgency: 'Urgent',
    description: 'Pre-position rescue boat to Sector 7 Bridge prior to projected peak inflow at 03:30 UTC. Evidence: #RG-402.',
    action_label: 'Approve Dispatch',
    status: 'pending',
  },
  {
    id: 'PROP-410',
    title: 'Open Eastside Shelter',
    agent: 'Preparedness Agent • 88% confidence',
    confidence_pct: 88,
    urgency: 'High',
    description: 'Northside shelter is at 78% occupancy. Activate 120 backup beds at Eastside Civic Hall.',
    action_label: 'Approve Activation',
    status: 'pending',
  },
];

export const DEMO_SHELTERS = [
  {
    id: 'SHL-01',
    name: 'Northside Community Hall',
    distanceKm: '1.4 km',
    bedsLabel: '142 / 220 beds',
    feature: 'Accessible',
    status: 'Open' as const,
  },
  {
    id: 'SHL-02',
    name: 'Eastside Civic Centre',
    distanceKm: '2.8 km',
    bedsLabel: '120 / 120 beds',
    feature: 'Backup power',
    status: 'Open' as const,
  },
];

export const DEMO_CHECKLIST_ITEMS = [
  {
    id: 'chk-1',
    label: '72-hour drinking water & prescription medications packed',
    defaultChecked: true,
  },
  {
    id: 'chk-2',
    label: 'Emergency power bank charged & offline shelter map saved',
    defaultChecked: true,
  },
  {
    id: 'chk-3',
    label: 'Move vehicles & ground-floor valuables above 1.5 m mark',
    defaultChecked: false,
  },
];

export const DEMO_AGENT_PIPELINE = [
  {
    step: '01 • EVIDENCE AGENT',
    status: 'Completed' as const,
    statusVariant: 'safe' as const,
    highlighted: false,
    headline: 'Correlating River Gauge & Radar',
    output: 'Output: Sector 7 water level 4.82 m (+0.18 m/hr); levee seepage corroborated by 2 sensors.',
    refs: 'RG-402, RAD-09',
    confidence: '94% (±3%)',
    provider: 'OCI GenAI',
    latencyRetry: '310 ms / 0',
  },
  {
    step: '02 • PREPAREDNESS AGENT',
    status: 'Completed' as const,
    statusVariant: 'safe' as const,
    highlighted: false,
    headline: 'Drafting Resident Advisories',
    output: 'Output: Evacuation route brief for 1,420 households; Eastside shelter overflow flagged.',
    refs: 'CEN-S7, SHL-04',
    confidence: '88% (±5%)',
    provider: 'OCI GenAI',
    latencyRetry: '380 ms / 0',
  },
  {
    step: '03 • COORDINATION AGENT',
    status: 'Awaiting Approval' as const,
    statusVariant: 'warning' as const,
    highlighted: true,
    headline: 'Staging Swift-Water Unit B4',
    output: 'Output: Proposed dispatch of Unit B4 to Sector 7 Bridge; ETA 14 min. Pending human sign-off.',
    refs: 'UNIT-B4, INC-0841',
    confidence: '92% (±4%)',
    provider: 'Anthropic Claude',
    latencyRetry: '440 ms / 1',
  },
  {
    step: '04 • VERIFICATION AGENT',
    status: 'Verified' as const,
    statusVariant: 'safe' as const,
    highlighted: false,
    headline: 'Auditing Evidence & Constraints',
    output: 'Output: Zero hallucinated coordinates detected. All 4 source timestamps within 120s window.',
    refs: 'AUD-90482',
    confidence: '97% (±1%)',
    provider: 'Rust Rule Engine',
    latencyRetry: '290 ms / 0',
  },
];

export const DEMO_AGENT_EXECUTION_HISTORY = [
  {
    timestamp: '02:09:48 UTC',
    agent: 'Verification Agent',
    operation: 'Validate dispatch constraints for INC-0841',
    provider: 'Rust Rule Engine',
    latency: '290 ms',
    status: 'Passed',
    variant: 'safe' as const,
  },
  {
    timestamp: '02:09:47 UTC',
    agent: 'Coordination Agent',
    operation: 'Propose Swift-Water Unit B4 staging',
    provider: 'Anthropic Claude',
    latency: '440 ms',
    status: 'Retry (1)',
    variant: 'warning' as const,
  },
  {
    timestamp: '02:09:45 UTC',
    agent: 'Evidence Agent',
    operation: 'Ingest #RG-402 & Doppler radar sweep',
    provider: 'OCI GenAI',
    latency: '310 ms',
    status: 'Passed',
    variant: 'safe' as const,
  },
];

export const DEMO_AUDIT_LOGS = [
  {
    timestamp: '02:09:12 UTC',
    actor: 'coord-04 (Coordinator)',
    action: 'Approved AI task #TSK-409',
    outcome: 'Recorded',
    variant: 'safe' as const,
  },
  {
    timestamp: '02:04:51 UTC',
    actor: 'edge-waf (Cloudflare)',
    action: 'Blocked burst on /api/v1/telemetry',
    outcome: 'Mitigated',
    variant: 'warning' as const,
  },
  {
    timestamp: '01:58:03 UTC',
    actor: 'admin-01 (SysAdmin)',
    action: 'Rotated sensor ingestion key',
    outcome: 'Verified',
    variant: 'safe' as const,
  },
];

export const DEMO_REST_ENDPOINTS = [
  {
    method: 'GET',
    endpoint: '/api/v1/incidents',
    purpose: 'List active incidents with severity & region filters',
    authScope: 'Coordinator, Admin',
  },
  {
    method: 'POST',
    endpoint: '/api/v1/agents/proposals/{id}/approve',
    purpose: 'Record human sign-off on Coordination Agent task',
    authScope: 'Coordinator',
  },
  {
    method: 'GET',
    endpoint: '/api/v1/residents/warnings',
    purpose: 'Fetch verified location-based alerts & shelters',
    authScope: 'Resident',
  },
];
