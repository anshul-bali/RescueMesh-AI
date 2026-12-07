import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { ThemeProvider } from './lib/theme';
import { AuthProvider } from './lib/auth';
import { PublicHomepage } from './pages/PublicHomepage';
import { AuthPage } from './pages/AuthPage';
import { ResidentDashboardPage } from './pages/ResidentDashboardPage';
import { CoordinatorCommandCentrePage } from './pages/CoordinatorCommandCentrePage';
import { AdminDashboardPage } from './pages/AdminDashboardPage';
import { AiOperationsCentrePage } from './pages/AiOperationsCentrePage';
import { DisasterIntelligenceMapPage } from './pages/DisasterIntelligenceMapPage';
import { SystemStatusApiDocsPage } from './pages/SystemStatusApiDocsPage';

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
          <BrowserRouter>
            <Routes>
              <Route path="/" element={<PublicHomepage />} />
              <Route path="/auth" element={<AuthPage />} />
              <Route path="/resident" element={<ResidentDashboardPage />} />
              <Route path="/coordinator" element={<CoordinatorCommandCentrePage />} />
              <Route path="/admin" element={<AdminDashboardPage />} />
              <Route path="/ai-operations" element={<AiOperationsCentrePage />} />
              <Route path="/map" element={<DisasterIntelligenceMapPage />} />
              <Route path="/status" element={<SystemStatusApiDocsPage />} />
              <Route path="*" element={<Navigate to="/" replace />} />
            </Routes>
          </BrowserRouter>
        </AuthProvider>
      </ThemeProvider>
    </QueryClientProvider>
  );
}

export default App;
