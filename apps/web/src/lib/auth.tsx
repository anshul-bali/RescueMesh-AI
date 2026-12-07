import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { apiClient, getStoredToken, setStoredToken, type AuthUser } from './api';

export type UserRole = 'resident' | 'coordinator' | 'admin';

interface AuthContextValue {
  user: AuthUser | null;
  demoRole: UserRole;
  setDemoRole: (role: UserRole) => void;
  login: (email: string, password: string) => Promise<AuthUser>;
  register: (email: string, password: string, fullName: string, role?: UserRole) => Promise<AuthUser>;
  logout: () => void;
}

const AuthContext = createContext<AuthContextValue | null>(null);
const DEMO_ROLE_KEY = 'rescuemesh-demo-role';

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<AuthUser | null>(null);
  const [demoRole, setDemoRoleState] = useState<UserRole>(() => {
    if (typeof window === 'undefined') return 'coordinator';
    const saved = window.localStorage.getItem(DEMO_ROLE_KEY);
    return saved === 'resident' || saved === 'coordinator' || saved === 'admin' ? saved : 'coordinator';
  });

  useEffect(() => {
    const token = getStoredToken();
    if (!token) return;
    apiClient
      .getMe()
      .then((me) => setUser(me))
      .catch(() => {
        setStoredToken(null);
      });
  }, []);

  const setDemoRole = (role: UserRole) => {
    setDemoRoleState(role);
    if (typeof window !== 'undefined') {
      window.localStorage.setItem(DEMO_ROLE_KEY, role);
    }
  };

  const login = async (email: string, password: string) => {
    const res = await apiClient.login({ email, password });
    setStoredToken(res.token);
    setUser(res.user);
    setDemoRole(res.user.role);
    return res.user;
  };

  const register = async (email: string, password: string, fullName: string, role: UserRole = 'resident') => {
    const res = await apiClient.register({ email, password, full_name: fullName, role });
    setStoredToken(res.token);
    setUser(res.user);
    setDemoRole(res.user.role);
    return res.user;
  };

  const logout = () => {
    setStoredToken(null);
    setUser(null);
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
