import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { API_BASE } from './api';
import { useAuth } from './auth';

export type RealtimeStatus = 'connected' | 'reconnecting' | 'offline' | 'idle';

interface RealtimeContextValue {
  status: RealtimeStatus;
  isOnline: boolean;
  lastEventAt: string | null;
}

const RealtimeContext = createContext<RealtimeContextValue>({
  status: 'idle',
  isOnline: true,
  lastEventAt: null,
});

export function RealtimeProvider({ children }: { children: ReactNode }) {
  const { user } = useAuth();
  const queryClient = useQueryClient();
  const [isOnline, setIsOnline] = useState<boolean>(
    typeof navigator !== 'undefined' ? navigator.onLine : true,
  );
  const [status, setStatus] = useState<RealtimeStatus>('idle');
  const [lastEventAt, setLastEventAt] = useState<string | null>(null);

  useEffect(() => {
    const onOnline = () => setIsOnline(true);
    const onOffline = () => {
      setIsOnline(false);
      setStatus('offline');
    };
    window.addEventListener('online', onOnline);
    window.addEventListener('offline', onOffline);
    return () => {
      window.removeEventListener('online', onOnline);
      window.removeEventListener('offline', onOffline);
    };
  }, []);

  useEffect(() => {
    if (!user || !isOnline) {
      setStatus(isOnline ? 'idle' : 'offline');
      return;
    }

    const url = `${API_BASE}/api/v1/events/stream`;
    let es: EventSource | null = null;
    try {
      es = new EventSource(url, { withCredentials: true });
    } catch {
      setStatus('reconnecting');
      return;
    }

    const touch = () => setLastEventAt(new Date().toISOString());

    es.onopen = () => setStatus('connected');
    es.onerror = () => {
      setStatus(navigator.onLine ? 'reconnecting' : 'offline');
    };

    const topics: Array<{ event: string; keys: string[][] }> = [
      { event: 'connected', keys: [] },
      { event: 'agent.run.queued', keys: [['agent-runs']] },
      { event: 'agent.evidence.completed', keys: [['agent-runs'], ['evidence']] },
      { event: 'agent.preparedness.completed', keys: [['agent-runs']] },
      { event: 'agent.run.awaiting_approval', keys: [['agent-runs'], ['proposals']] },
      { event: 'agent.run.cancelled', keys: [['agent-runs']] },
      { event: 'coordination.proposal.awaiting_approval', keys: [['proposals'], ['notifications']] },
      { event: 'alert.issued', keys: [['alerts'], ['warnings'], ['notifications']] },
      { event: 'verification.recorded', keys: [['verifications'], ['proposals'], ['notifications']] },
    ];

    for (const item of topics) {
      es.addEventListener(item.event, () => {
        touch();
        for (const k of item.keys) {
          void queryClient.invalidateQueries({ queryKey: k });
        }
      });
    }

    return () => {
      es?.close();
    };
  }, [user, isOnline, queryClient]);

  return (
    <RealtimeContext.Provider value={{ status, isOnline, lastEventAt }}>
      {children}
    </RealtimeContext.Provider>
  );
}

export function useRealtime() {
  return useContext(RealtimeContext);
}
