import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { ThemeProvider } from './lib/theme';
import { AuthProvider } from './lib/auth';
import { RealtimeProvider } from './lib/realtime';
import { ProtectedRoute } from './components/auth/ProtectedRoute';
import { PublicHomepage } from './pages/PublicHomepage';
import { ExploreDemoPage } from './pages/ExploreDemoPage';
import { AuthPage } from './pages/AuthPage';
import { ResidentDashboardPage } from './pages/ResidentDashboardPage';
import { CoordinatorCommandCentrePage } from './pages/CoordinatorCommandCentrePage';
import { AdminDashboardPage } from './pages/AdminDashboardPage';
import { AiOperationsCentrePage } from './pages/AiOperationsCentrePage';
import { DisasterIntelligenceMapPage } from './pages/DisasterIntelligenceMapPage';
import { SystemStatusApiDocsPage } from './pages/SystemStatusApiDocsPage';
import type { UserRole } from './lib/api';

const ALL_AUTHENTICATED_OR_DEMO: UserRole[] = [
  'resident',
  'coordinator',
  'administrator',
  'demo_resident',
  'demo_coordinator',
  'demo_administrator',
];

const COORDINATOR_OR_ADMIN: UserRole[] = [
  'coordinator',
  'administrator',
  'demo_coordinator',
  'demo_administrator',
];

const ADMIN_ONLY: UserRole[] = ['administrator', 'demo_administrator'];

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      refetchOnWindowFocus: false,
    },
  },
});

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <AuthProvider>
          <RealtimeProvider>
            <BrowserRouter>
              <Routes>
                <Route path="/" element={<PublicHomepage />} />
                <Route path="/demo" element={<ExploreDemoPage />} />
                <Route path="/auth" element={<AuthPage />} />
                <Route path="/status" element={<SystemStatusApiDocsPage />} />
                <Route
                  path="/resident"
                  element={
                    <ProtectedRoute allowedRoles={ALL_AUTHENTICATED_OR_DEMO}>
                      <ResidentDashboardPage />
                    </ProtectedRoute>
                  }
                />
                <Route
                  path="/map"
                  element={
                    <ProtectedRoute allowedRoles={ALL_AUTHENTICATED_OR_DEMO}>
                      <DisasterIntelligenceMapPage />
                    </ProtectedRoute>
                  }
                />
                <Route
                  path="/coordinator"
                  element={
                    <ProtectedRoute allowedRoles={COORDINATOR_OR_ADMIN}>
                      <CoordinatorCommandCentrePage />
                    </ProtectedRoute>
                  }
                />
                <Route
                  path="/ai-operations"
                  element={
                    <ProtectedRoute allowedRoles={COORDINATOR_OR_ADMIN}>
                      <AiOperationsCentrePage />
                    </ProtectedRoute>
                  }
                />
                <Route
                  path="/admin"
                  element={
                    <ProtectedRoute allowedRoles={ADMIN_ONLY}>
                      <AdminDashboardPage />
                    </ProtectedRoute>
                  }
                />
                <Route path="*" element={<Navigate to="/" replace />} />
              </Routes>
            </BrowserRouter>
          </RealtimeProvider>
        </AuthProvider>
      </ThemeProvider>
    </QueryClientProvider>
  );
}

export default App;
