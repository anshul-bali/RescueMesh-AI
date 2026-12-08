import { useEffect, useState, type FormEvent } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import { AlertTriangle, ClipboardCheck, CloudRain, KeyRound, ShieldCheck, Siren } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Alert } from '../components/ui/Alert';
import { Badge } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card, MetricCard } from '../components/ui/Card';
import { ResilientImage } from '../components/ui/ResilientImage';
import {
  apiClient,
  type PreparednessChecklistItem,
  type ShelterRecord,
} from '../lib/api';
import { useAuth } from '../lib/auth';
import {
  DEMO_CHECKLIST_ITEMS,
  DEMO_SHELTERS,
  STITCH_LOWER_BASIN_MAP_URL,
} from '../data/syntheticDemo';

const DEFAULT_CHECKLIST: PreparednessChecklistItem[] = DEMO_CHECKLIST_ITEMS.map((item) => ({
  id: item.id,
  label: item.label,
  completed: false,
  category: 'household',
}));

export function ResidentDashboardPage() {
  const { user, isDemoMode, isServerDemoSession, activeRole, refreshUser } = useAuth();
  const queryClient = useQueryClient();

  const [assistType, setAssistType] = useState('Mobility / Evacuation Transport');
  const [assistNotes, setAssistNotes] = useState('');
  const [assistFeedback, setAssistFeedback] = useState<{ tone: 'safe' | 'error'; text: string } | null>(null);

  const [householdSize, setHouseholdSize] = useState(1);
  const [checklist, setChecklist] = useState<PreparednessChecklistItem[]>(DEFAULT_CHECKLIST);

  // Encrypted profile state
  const [fullName, setFullName] = useState('');
  const [phone, setPhone] = useState('');
  const [address, setAddress] = useState('');
  const [medicalNotes, setMedicalNotes] = useState('');
  const [latStr, setLatStr] = useState('17.4065');
  const [lonStr, setLonStr] = useState('78.4772');
  const [profileMsg, setProfileMsg] = useState<string | null>(null);

  // MFA enrollment state
  const [mfaSecret, setMfaSecret] = useState<string | null>(null);
  const [mfaCodeInput, setMfaCodeInput] = useState('');
  const [recoveryCodes, setRecoveryCodes] = useState<string[]>([]);
  const [securityMsg, setSecurityMsg] = useState<string | null>(null);

  const warningsQuery = useQuery({
    queryKey: ['warnings'],
    queryFn: () => apiClient.getResidentWarnings(),
    enabled: !isDemoMode && Boolean(user),
  });
  const alertsQuery = useQuery({
    queryKey: ['alerts'],
    queryFn: () => apiClient.getAlerts(),
    enabled: !isDemoMode && Boolean(user),
  });
  const weatherQuery = useQuery({
    queryKey: ['weather-observations'],
    queryFn: () => apiClient.getWeatherObservations(),
    enabled: !isDemoMode && Boolean(user),
  });
  const planQuery = useQuery({
    queryKey: ['preparedness-plan'],
    queryFn: () => apiClient.getPreparednessPlan(),
    enabled: !isDemoMode && Boolean(user),
  });
  const profileQuery = useQuery({
    queryKey: ['identity-profile'],
    queryFn: () => apiClient.getProfile(),
    enabled: !isDemoMode && Boolean(user),
  });
  const myRequestsQuery = useQuery({
    queryKey: ['my-assistance-requests'],
    queryFn: () => apiClient.getMyAssistanceRequests(),
    enabled: !isDemoMode && Boolean(user),
  });
  const sessionsQuery = useQuery({
    queryKey: ['auth-sessions'],
    queryFn: () => apiClient.getSessions(),
    enabled: !isDemoMode && Boolean(user),
  });
  const notificationsQuery = useQuery({
    queryKey: ['notifications'],
    queryFn: () => apiClient.getNotifications(),
    enabled: !isDemoMode && Boolean(user),
  });

  useEffect(() => {
    if (planQuery.data) {
      setHouseholdSize(planQuery.data.household_size);
      if (planQuery.data.checklist.length > 0) {
        setChecklist(planQuery.data.checklist);
      }
    }
  }, [planQuery.data]);

  useEffect(() => {
    if (profileQuery.data) {
      setFullName(profileQuery.data.user.full_name);
      const s = profileQuery.data.sensitive;
      if (s) {
        setPhone(s.phone_number ?? '');
        setAddress(s.household_address ?? '');
        setMedicalNotes(s.medical_notes ?? '');
        if (s.precise_lat != null) setLatStr(String(s.precise_lat));
        if (s.precise_lon != null) setLonStr(String(s.precise_lon));
      }
    }
  }, [profileQuery.data]);

  const planMutation = useMutation({
    mutationFn: (nextChecklist: PreparednessChecklistItem[]) =>
      apiClient.upsertPreparednessPlan({
        household_size: householdSize,
        checklist: nextChecklist,
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['preparedness-plan'] });
    },
  });

  const assistMutation = useMutation({
    mutationFn: () =>
      apiClient.submitAssistanceRequest({
        assistance_type: assistType,
        household_notes: assistNotes.trim(),
      }),
    onSuccess: (res) => {
      setAssistNotes('');
      setAssistFeedback({
        tone: 'safe',
        text: `Request ${res.request_id} encrypted & persisted (${res.status}).`,
      });
      void queryClient.invalidateQueries({ queryKey: ['my-assistance-requests'] });
    },
    onError: (err) => {
      setAssistFeedback({
        tone: 'error',
        text: err instanceof Error ? err.message : 'Unable to submit request',
      });
    },
  });

  const profileMutation = useMutation({
    mutationFn: () =>
      apiClient.updateProfile({
        full_name: fullName.trim() || undefined,
        sensitive: {
          phone_number: phone.trim() || null,
          household_address: address.trim() || null,
          medical_notes: medicalNotes.trim() || null,
          precise_lat: Number.isFinite(Number(latStr)) ? Number(latStr) : null,
          precise_lon: Number.isFinite(Number(lonStr)) ? Number(lonStr) : null,
        },
      }),
    onSuccess: (updated) => {
      setProfileMsg(`Profile encrypted (key ${updated.encryption_key_version}) & saved to Oracle.`);
      void queryClient.invalidateQueries({ queryKey: ['identity-profile'] });
    },
    onError: (err) => {
      setProfileMsg(err instanceof Error ? err.message : 'Profile save failed');
    },
  });

  const handleToggleChecklist = (id: string, checked: boolean) => {
    const next = checklist.map((item) =>
      item.id === id ? { ...item, completed: checked } : item,
    );
    setChecklist(next);
    if (!isDemoMode && user) {
      planMutation.mutate(next);
    }
  };

  const handleAssistanceSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!assistNotes.trim()) {
      setAssistFeedback({
        tone: 'error',
        text: 'Please provide household location or support notes before submitting.',
      });
      return;
    }
    if (isDemoMode) {
      setAssistFeedback({
        tone: 'safe',
        text: 'Demo Mode: Assistance simulation recorded locally (no database write).',
      });
      return;
    }
    assistMutation.mutate();
  };

  const handleEnrollMfa = async () => {
    setSecurityMsg(null);
    try {
      const res = await apiClient.enrollMfa();
      setMfaSecret(res.secret_base32);
      setSecurityMsg('MFA secret generated. Scan or enter key in authenticator app, then verify.');
    } catch (err) {
      setSecurityMsg(err instanceof Error ? err.message : 'MFA enrollment failed');
    }
  };

  const handleVerifyMfa = async () => {
    if (!mfaCodeInput.trim()) return;
    try {
      const res = await apiClient.verifyMfa(mfaCodeInput.trim());
      setRecoveryCodes(res.recovery_codes);
      setMfaSecret(null);
      setMfaCodeInput('');
      setSecurityMsg('MFA enabled. Store your recovery codes securely.');
      await refreshUser();
    } catch (err) {
      setSecurityMsg(err instanceof Error ? err.message : 'MFA verification failed');
    }
  };

  const handleRevokeSession = async (id: string) => {
    await apiClient.revokeSession(id);
    void queryClient.invalidateQueries({ queryKey: ['auth-sessions'] });
  };

  const shelters: ShelterRecord[] = isDemoMode
    ? DEMO_SHELTERS.map((s) => ({
        id: s.id,
        name: s.name,
        sector: 'Sector 7',
        distance_km: 1.4,
        available_beds: 142,
        total_beds: 220,
        accessibility: s.feature,
        status: s.status,
      }))
    : (warningsQuery.data?.shelters ?? []);

  const alerts = alertsQuery.data ?? [];
  const latestAlert = alerts[0];
  const latestWeather = (weatherQuery.data ?? [])[0];
  const requests = myRequestsQuery.data ?? [];
  const latestRequest = requests[0];

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Household risk status, warnings, and shelters are simulated."
      roleLabel={`ROLE: ${(activeRole ?? 'resident').toUpperCase()}`}
      title="Resident Preparedness & Safety"
      subtitle={
        isDemoMode
          ? 'Maya Lin • 418 Riverview Terrace, Sector 7 (Demo Fixture)'
          : `${user?.full_name ?? 'Resident'} • ${address || 'Location preferences encrypted in Oracle'}`
      }
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">
              Household
            </span>
            <span className="text-label-md text-on-safe-container dark:text-dark-primary">
              {householdSize} Members
            </span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
            AES-256-GCM {profileQuery.data?.encryption_key_version ?? 'v1'}
          </p>
        </div>
      }
    >
      {/* Emergency Advisory Banner */}
      <Alert
        variant="critical"
        icon={<Siren className="w-5 h-5 shrink-0" aria-hidden="true" />}
        actions={
          <a
            href="#shelters"
            className="px-3 py-1.5 rounded bg-critical-red text-pure-white text-label-md"
          >
            View Shelters
          </a>
        }
      >
        <div>
          <p className="text-label-lg">
            {isDemoMode
              ? 'Simulated Flash Flood Advisory — Sector 7 Lowlands'
              : latestAlert
                ? `${latestAlert.severity} Advisory: ${latestAlert.title}`
                : warningsQuery.data?.advisory ?? 'Monitoring local hazard channels'}
          </p>
          <p className="text-body-md">
            {latestAlert
              ? `${latestAlert.body} (Issued ${latestAlert.issued_at} — informational platform alert)`
              : 'Prepare household kit and follow official local emergency management orders.'}
          </p>
        </div>
      </Alert>

      {/* Top Status Cards */}
      <section className="grid grid-cols-1 md:grid-cols-3 gap-gutter-md items-stretch">
        <MetricCard
          label="Active Alerts"
          value={isDemoMode ? '1 Advisory' : String(alerts.length)}
          icon={<AlertTriangle className="w-4 h-4 text-high-severity-orange" aria-hidden="true" />}
          footer={
            <Badge tone={alerts.length > 0 ? 'high' : 'safe'} className="self-start">
              {alertsQuery.isLoading ? 'Syncing Oracle...' : `${alerts.length} Org Alert(s)`}
            </Badge>
          }
        />

        <MetricCard
          label="Weather Observations"
          value={
            isDemoMode
              ? '38 mm/hr • 14°C'
              : latestWeather
                ? `${latestWeather.rainfall_mm_hr} mm/hr • ${latestWeather.temperature_c}°C`
                : weatherQuery.isLoading
                  ? 'Loading...'
                  : 'No local station'
          }
          icon={<CloudRain className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              {latestWeather
                ? `Wind ${latestWeather.wind_direction} ${latestWeather.wind_kmh} km/h`
                : 'Live Open-Meteo telemetry feed'}
            </span>
          }
        />

        <MetricCard
          label="My Assistance Requests"
          value={
            isDemoMode
              ? '#REQ-1042'
              : latestRequest
                ? latestRequest.id
                : myRequestsQuery.isLoading
                  ? 'Loading...'
                  : 'None Submitted'
          }
          icon={<ClipboardCheck className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={
            <Badge tone={latestRequest ? 'safe' : 'neutral'} className="self-start">
              {latestRequest ? `Status: ${latestRequest.status}` : `${requests.length} total`}
            </Badge>
          }
        />
      </section>

      {/* Main Grid */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-gutter-lg items-start">
        {/* Left 7 Cols */}
        <div className="xl:col-span-7 flex flex-col gap-gutter-lg">
          <Card className="overflow-hidden">
            <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
              <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                Local Hazard &amp; Shelter Map
              </h2>
              <Link
                to="/map"
                className="text-label-lg text-light-primary dark:text-dark-primary hover:underline"
              >
                Open Full Map
              </Link>
            </div>
            <ResilientImage
              src={STITCH_LOWER_BASIN_MAP_URL}
              alt="Local flood risk map for resident sector"
              className="w-full h-56 object-cover"
              fallbackLabel="Local Hazard Map"
            />
          </Card>

          <Card className="p-gutter-lg">
            <div className="flex flex-wrap items-center justify-between gap-gutter-sm mb-gutter-md">
              <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                Preparedness Checklist
              </h2>
              <div className="flex items-center gap-2">
                <label htmlFor="household-size" className="text-label-md">
                  Household:
                </label>
                <input
                  id="household-size"
                  type="number"
                  min={1}
                  max={20}
                  value={householdSize}
                  onChange={(e) => setHouseholdSize(Number(e.target.value) || 1)}
                  className="w-16 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2 py-1 text-label-md"
                />
                {!isDemoMode ? (
                  <Button
                    variant="secondary"
                    disabled={planMutation.isPending}
                    onClick={() => planMutation.mutate(checklist)}
                  >
                    {planMutation.isPending ? 'Saving...' : 'Save Plan'}
                  </Button>
                ) : null}
              </div>
            </div>
            <div className="flex flex-col gap-gutter-sm">
              {checklist.map((item) => (
                <label
                  key={item.id}
                  className="flex items-center gap-gutter-sm p-2.5 rounded border border-light-outline-variant dark:border-dark-outline-variant cursor-pointer"
                >
                  <input
                    type="checkbox"
                    checked={item.completed}
                    onChange={(e) => handleToggleChecklist(item.id, e.target.checked)}
                    className="rounded text-teal"
                  />
                  <span className="text-body-md">{item.label}</span>
                </label>
              ))}
            </div>
          </Card>

          {/* Resident Encrypted Profile & Location Preferences */}
          {!isDemoMode && user ? (
            <Card className="p-gutter-lg flex flex-col gap-gutter-sm">
              <h2 className="font-title text-title-md">
                Encrypted Household Profile &amp; Location Preferences
              </h2>
              <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Protected with AES-256-GCM envelope encryption in Oracle USERS.
              </p>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-gutter-sm">
                <input
                  type="text"
                  aria-label="Full Name"
                  value={fullName}
                  onChange={(e) => setFullName(e.target.value)}
                  placeholder="Full Name"
                  className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 text-body-md"
                />
                <input
                  type="text"
                  aria-label="Phone Number"
                  value={phone}
                  onChange={(e) => setPhone(e.target.value)}
                  placeholder="Phone (+1-555-...)"
                  className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 text-body-md"
                />
                <input
                  type="text"
                  aria-label="Household Address"
                  value={address}
                  onChange={(e) => setAddress(e.target.value)}
                  placeholder="Household Street / Sector"
                  className="sm:col-span-2 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 text-body-md"
                />
                <input
                  type="text"
                  aria-label="Latitude"
                  value={latStr}
                  onChange={(e) => setLatStr(e.target.value)}
                  placeholder="Latitude"
                  className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 font-mono text-mono-md"
                />
                <input
                  type="text"
                  aria-label="Longitude"
                  value={lonStr}
                  onChange={(e) => setLonStr(e.target.value)}
                  placeholder="Longitude"
                  className="rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 font-mono text-mono-md"
                />
                <input
                  type="text"
                  aria-label="Medical or Mobility Notes"
                  value={medicalNotes}
                  onChange={(e) => setMedicalNotes(e.target.value)}
                  placeholder="Encrypted medical / accessibility notes"
                  className="sm:col-span-2 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-3 py-2 text-body-md"
                />
              </div>
              <div className="flex items-center justify-between pt-2">
                <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {profileMsg ?? ''}
                </span>
                <Button
                  disabled={profileMutation.isPending}
                  onClick={() => profileMutation.mutate()}
                >
                  {profileMutation.isPending ? 'Encrypting...' : 'Save Encrypted Profile'}
                </Button>
              </div>
            </Card>
          ) : null}
        </div>

        {/* Right 5 Cols */}
        <div className="xl:col-span-5 flex flex-col gap-gutter-lg">
          <section
            id="shelters"
            className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col gap-gutter-sm"
          >
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
              Verified Shelters
            </h2>
            {warningsQuery.isLoading ? (
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Loading shelters...
              </p>
            ) : shelters.length === 0 ? (
              <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                No shelters registered in your organisation yet.
              </p>
            ) : (
              shelters.map((shelter) => (
                <div
                  key={shelter.id}
                  className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between"
                >
                  <div>
                    <p className="text-body-md font-semibold">{shelter.name}</p>
                    <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                      {shelter.sector} • {shelter.available_beds} / {shelter.total_beds} beds •{' '}
                      {shelter.accessibility}
                    </p>
                  </div>
                  <Badge tone={shelter.status === 'Open' ? 'safe' : 'warning'}>
                    {shelter.status}
                  </Badge>
                </div>
              ))
            )}
          </section>

          <Card className="p-gutter-lg">
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface mb-gutter-sm">
              Request Emergency Assistance
            </h2>
            <form className="flex flex-col gap-gutter-sm" onSubmit={handleAssistanceSubmit}>
              <div>
                <label
                  htmlFor="assist-type"
                  className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1"
                >
                  Assistance Type
                </label>
                <select
                  id="assist-type"
                  value={assistType}
                  onChange={(e) => setAssistType(e.target.value)}
                  className="w-full rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-body-md px-3 py-2"
                >
                  <option>Mobility / Evacuation Transport</option>
                  <option>Medical Supply Delivery</option>
                  <option>Wellness Check</option>
                </select>
              </div>
              <div>
                <label
                  htmlFor="assist-notes"
                  className="block text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mb-1"
                >
                  Household Notes
                </label>
                <textarea
                  id="assist-notes"
                  rows={2}
                  value={assistNotes}
                  onChange={(e) => setAssistNotes(e.target.value)}
                  placeholder="Specify mobility needs, pets, or access constraints..."
                  className="w-full rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface text-body-md px-3 py-2"
                />
              </div>
              <Button
                type="submit"
                disabled={assistMutation.isPending}
                className="w-full py-2.5"
              >
                {assistMutation.isPending ? 'Encrypting & Submitting...' : 'Submit Assistance Request'}
              </Button>
              {assistFeedback ? (
                <p
                  role="alert"
                  className={`text-label-md px-2.5 py-1.5 rounded ${
                    assistFeedback.tone === 'error'
                      ? 'bg-critical-container text-on-critical-container'
                      : 'bg-safe-container text-on-safe-container'
                  }`}
                >
                  {assistFeedback.text}
                </p>
              ) : null}
            </form>
          </Card>

          {/* Assistance Request History */}
          {!isDemoMode && user ? (
            <Card className="p-gutter-lg flex flex-col gap-gutter-sm">
              <h2 className="font-title text-title-md">Assistance Request History</h2>
              {requests.length === 0 ? (
                <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  No assistance requests submitted yet.
                </p>
              ) : (
                requests.map((r) => (
                  <div
                    key={r.id}
                    className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between"
                  >
                    <div>
                      <p className="font-mono text-label-lg">{r.id}</p>
                      <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                        {r.assistance_type}
                      </p>
                    </div>
                    <Badge tone={r.status === 'completed' ? 'safe' : 'warning'}>{r.status}</Badge>
                  </div>
                ))
              )}
            </Card>
          ) : null}

          {/* Notifications + MFA & Active Sessions */}
          {!isDemoMode && user ? (
            <Card className="p-gutter-lg flex flex-col gap-gutter-sm">
              <div className="flex items-center justify-between">
                <h2 className="font-title text-title-md flex items-center gap-2">
                  <KeyRound className="w-4 h-4 text-teal" aria-hidden="true" />
                  MFA &amp; Active Sessions
                </h2>
                <Badge tone={user.mfa_enabled ? 'safe' : 'warning'}>
                  {user.mfa_enabled ? 'MFA Enabled' : 'MFA Off'}
                </Badge>
              </div>

              {!user.mfa_enabled ? (
                <div className="flex flex-col gap-2">
                  {isServerDemoSession ? (
                    <Button
                      variant="secondary"
                      disabled
                      title="MFA enrollment is disabled inside public demonstration sandboxes"
                    >
                      Enroll TOTP MFA (Disabled in Demo)
                    </Button>
                  ) : !mfaSecret ? (
                    <Button variant="secondary" onClick={handleEnrollMfa}>
                      Enroll TOTP MFA
                    </Button>
                  ) : (
                    <div className="flex flex-col gap-2">
                      <p className="font-mono text-label-md break-all bg-light-surface-container dark:bg-dark-surface-container p-2 rounded">
                        Secret: {mfaSecret}
                      </p>
                      <div className="flex gap-2">
                        <input
                          type="text"
                          aria-label="Enter 6-digit MFA code"
                          value={mfaCodeInput}
                          onChange={(e) => setMfaCodeInput(e.target.value)}
                          placeholder="6-digit code"
                          className="flex-1 rounded border border-light-outline-variant dark:border-dark-outline-variant bg-light-surface dark:bg-dark-surface px-2.5 py-1.5 font-mono text-mono-md"
                        />
                        <Button onClick={handleVerifyMfa}>Verify MFA</Button>
                      </div>
                    </div>
                  )}
                </div>
              ) : null}

              {recoveryCodes.length > 0 ? (
                <div className="p-2 rounded bg-warning-container text-on-warning-container font-mono text-label-md">
                  Recovery Codes: {recoveryCodes.join(' ')}
                </div>
              ) : null}
              {securityMsg ? <p className="text-label-md">{securityMsg}</p> : null}

              <div className="pt-2 border-t border-light-outline-variant dark:border-dark-outline-variant flex flex-col gap-1.5">
                <p className="text-label-md font-semibold">
                  Sessions ({(sessionsQuery.data ?? []).length}) • Notifications (
                  {(notificationsQuery.data ?? []).length})
                </p>
                {(sessionsQuery.data ?? []).slice(0, 3).map((s) => (
                  <div key={s.id} className="flex items-center justify-between text-label-md">
                    <span className="font-mono truncate max-w-[180px]">
                      {s.current ? 'Current Device' : s.user_agent || s.id.slice(0, 8)}
                    </span>
                    <button
                      type="button"
                      onClick={() => void handleRevokeSession(s.id)}
                      className="text-critical-red hover:underline"
                    >
                      Revoke
                    </button>
                  </div>
                ))}
              </div>
            </Card>
          ) : (
            <Card className="p-gutter-md flex items-center justify-between">
              <div>
                <h3 className="text-label-lg text-light-on-surface dark:text-dark-on-surface flex items-center gap-1.5">
                  <ShieldCheck className="w-4 h-4 text-teal" aria-hidden="true" />
                  SMS &amp; Push Alerts
                </h3>
                <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  Critical &amp; High Severity enabled
                </p>
              </div>
              <Badge tone="safe">Active</Badge>
            </Card>
          )}
        </div>
      </div>
    </AppShell>
  );
}
