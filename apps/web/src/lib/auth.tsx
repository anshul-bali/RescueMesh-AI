import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { apiClient, setCsrfToken, type AuthUser, type RegisterResponse, type UserRole } from './api';

export type DemoRole = 'demo_resident' | 'demo_coordinator' | 'demo_administrator';

interface AuthContextValue {
  user: AuthUser | null;
  demoRole: DemoRole;
  setDemoRole: (role: DemoRole) => void;
  login: (email: string, password: string, totpCode?: string) => Promise<AuthUser>;
  register: (email: string, password: string, fullName: string) => Promise<RegisterResponse>;
  logout: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | null>(null);
const DEMO_ROLE_KEY = 'rescuemesh-demo-role';

export function routeForRole(role: UserRole): string {
  switch (role) {
    case 'administrator':
    case 'demo_administrator':
      return '/admin';
    case 'coordinator':
    case 'demo_coordinator':
      return '/coordinator';
    default:
      return '/resident';
  }
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<AuthUser | null>(null);
  const [demoRole, setDemoRoleState] = useState<DemoRole>(() => {
    if (typeof window === 'undefined') return 'demo_coordinator';
    const saved = window.localStorage.getItem(DEMO_ROLE_KEY);
    return saved === 'demo_resident' || saved === 'demo_coordinator' || saved === 'demo_administrator'
      ? saved
      : 'demo_coordinator';
  });

  useEffect(() => {
    apiClient
      .getMe()
      .then((me) => setUser(me))
      .catch(() => {
        // Unauthenticated session is expected on initial public visit
      });
  }, []);

  const setDemoRole = (role: DemoRole) => {
    setDemoRoleState(role);
    if (typeof window !== 'undefined') {
      window.localStorage.setItem(DEMO_ROLE_KEY, role);
    }
  };

  const login = async (email: string, password: string, totpCode?: string) => {
    const res = await apiClient.login({ email, password, totp_code: totpCode });
    setCsrfToken(res.csrf_token);
    setUser(res.user);
    return res.user;
  };

  const register = async (email: string, password: string, fullName: string) => {
    return apiClient.register({ email, password, full_name: fullName });
  };

  const logout = async () => {
    try {
      await apiClient.logout();
    } finally {
      setCsrfToken(null);
      setUser(null);
    }
  };

  return (
    <AuthContext.Provider value={{ user, demoRole, setDemoRole, login, register, logout }}>
      {children}
    </AuthContext.Provider>
  );
}

export function useAuth() {
  const ctx = useContext(AuthContext);
  if (!ctx) {
    throw new Error('useAuth must be used inside AuthProvider');
  }
  return ctx;
}
