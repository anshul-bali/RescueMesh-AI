import { useState, type FormEvent } from 'react';
import { Link } from 'react-router-dom';
import { AlertTriangle, ClipboardCheck, CloudRain, Siren } from 'lucide-react';
import { AppShell } from '../components/layout/AppShell';
import { Alert } from '../components/ui/Alert';
import { Badge } from '../components/ui/Badge';
import { Button } from '../components/ui/Button';
import { Card, MetricCard } from '../components/ui/Card';
import { ResilientImage } from '../components/ui/ResilientImage';
import { apiClient } from '../lib/api';
import {
  DEMO_CHECKLIST_ITEMS,
  DEMO_SHELTERS,
  STITCH_LOWER_BASIN_MAP_URL,
} from '../data/syntheticDemo';

export function ResidentDashboardPage() {
  const [checklist, setChecklist] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(DEMO_CHECKLIST_ITEMS.map((item) => [item.id, item.defaultChecked])),
  );
  const [assistType, setAssistType] = useState('Mobility / Evacuation Transport');
  const [assistNotes, setAssistNotes] = useState('');
  const [feedback, setFeedback] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleAssistanceSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setSubmitting(true);
    try {
      const res = await apiClient.submitAssistanceRequest({
        assistance_type: assistType,
        household_notes: assistNotes,
      });
      setFeedback(
        res.persisted_to_oracle
          ? `Request ${res.request_id} saved to Oracle Database. Dispatch queue notified.`
          : `Synthetic demo request ${res.request_id} logged. Dispatch queue notified.`,
      );
    } catch {
      setFeedback('Synthetic demo request logged. Dispatch queue notified.');
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <AppShell
      bannerMessage="Synthetic Demonstration Environment — Household risk status, warnings, and shelters are simulated."
      roleLabel="ROLE: RESIDENT DEMO"
      title="Resident Preparedness & Safety"
      subtitle="Maya Lin • 418 Riverview Terrace, Sector 7"
      sidebarFooter={
        <div className="p-gutter-sm rounded bg-light-surface-container dark:bg-dark-surface-container border border-light-outline-variant dark:border-dark-outline-variant">
          <div className="flex items-center justify-between">
            <span className="text-label-md text-light-on-surface dark:text-dark-on-surface">Household</span>
            <span className="text-label-md text-on-safe-container dark:text-dark-primary">3 Members</span>
          </div>
          <p className="font-mono text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant mt-1">
            Sector 7 • Zone B
          </p>
        </div>
      }
    >
      {/* Verified Emergency Warning Banner */}
      <Alert
        variant="critical"
        icon={<Siren className="w-5 h-5 shrink-0" aria-hidden="true" />}
        actions={
          <a href="#shelters" className="px-3 py-1.5 rounded bg-critical-red text-pure-white text-label-md">
            View Nearest Shelters
          </a>
        }
      >
        <div>
          <p className="text-label-lg">Verified Flash Flood Advisory — Sector 7 Lowlands</p>
          <p className="text-body-md">Issued at 02:05 UTC • Prepare evacuation kit and monitor Northside Shelter route.</p>
        </div>
      </Alert>

      {/* Top Status Cards */}
      <section className="grid grid-cols-1 md:grid-cols-3 gap-gutter-md items-stretch">
        <MetricCard
          label="Location Risk Status"
          value="High Flood Risk"
          icon={<AlertTriangle className="w-4 h-4 text-high-severity-orange" aria-hidden="true" />}
          footer={<Badge tone="high" className="self-start">River Gauge #RG-402: 4.82 m</Badge>}
        />

        <MetricCard
          label="Local Weather"
          value="38 mm/hr • 14°C"
          icon={<CloudRain className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={
            <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Wind SE 34 km/h • Heavy rain next 2h
            </span>
          }
        />

        <MetricCard
          label="Assistance Request"
          value="#REQ-1042"
          icon={<ClipboardCheck className="w-4 h-4 text-teal" aria-hidden="true" />}
          footer={<Badge tone="safe" className="self-start">Assigned • Transport T1</Badge>}
        />
      </section>

      {/* Main Grid */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-gutter-lg items-start">
        {/* Left 7 Cols */}
        <div className="xl:col-span-7 flex flex-col gap-gutter-lg">
          <Card className="overflow-hidden">
            <div className="px-gutter-md py-3 border-b border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between">
              <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                Local Flood Risk Map
              </h2>
              <Link to="/map" className="text-label-lg text-light-primary dark:text-dark-primary hover:underline">
                Open Full Map
              </Link>
            </div>
            <ResilientImage
              src={STITCH_LOWER_BASIN_MAP_URL}
              alt="Local flood risk map for Sector 7"
              className="w-full h-56 object-cover"
              fallbackLabel="Local Flood Risk Map — Sector 7"
            />
          </Card>

          <Card className="p-gutter-lg">
            <div className="flex items-center justify-between mb-gutter-md">
              <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
                Preparedness Checklist
              </h2>
              <span className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Preparedness Agent Guide
              </span>
            </div>
            <div className="flex flex-col gap-gutter-sm">
              {DEMO_CHECKLIST_ITEMS.map((item) => (
                <label
                  key={item.id}
                  className="flex items-center gap-gutter-sm p-2.5 rounded border border-light-outline-variant dark:border-dark-outline-variant cursor-pointer"
                >
                  <input
                    type="checkbox"
                    checked={Boolean(checklist[item.id])}
                    onChange={(e) => setChecklist((prev) => ({ ...prev, [item.id]: e.target.checked }))}
                    className="rounded text-teal"
                  />
                  <span className="text-body-md">{item.label}</span>
                </label>
              ))}
            </div>
          </Card>
        </div>

        {/* Right 5 Cols */}
        <div className="xl:col-span-5 flex flex-col gap-gutter-lg">
          <section
            id="shelters"
            className="bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant rounded-md p-gutter-lg flex flex-col gap-gutter-sm"
          >
            <h2 className="font-title text-title-md text-light-on-surface dark:text-dark-on-surface">
              Nearby Verified Shelters
            </h2>
            {DEMO_SHELTERS.map((shelter) => (
              <div
                key={shelter.id}
                className="p-gutter-sm rounded border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between"
              >
                <div>
                  <p className="text-body-md font-semibold">{shelter.name}</p>
                  <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {shelter.distanceKm} • {shelter.bedsLabel} • {shelter.feature}
                  </p>
                </div>
                <Badge tone="safe">{shelter.status}</Badge>
              </div>
            ))}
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
              <Button type="submit" disabled={submitting} className="w-full py-2.5">
                {submitting ? 'Submitting...' : 'Submit Assistance Request'}
              </Button>
              {feedback ? (
                <p className="text-label-md text-on-safe-container dark:text-safe-green">{feedback}</p>
              ) : null}
            </form>
          </Card>

          <Card className="p-gutter-md flex items-center justify-between">
            <div>
              <h3 className="text-label-lg text-light-on-surface dark:text-dark-on-surface">SMS &amp; Push Alerts</h3>
              <p className="text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Critical &amp; High Severity enabled
              </p>
            </div>
            <Badge tone="safe">Active</Badge>
          </Card>
        </div>
      </div>
    </AppShell>
  );
}
