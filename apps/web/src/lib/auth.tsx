import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import {
  apiClient,
  setCsrfToken,
  type AuthUser,
  type DemoSessionResponse,
  type RegisterResponse,
  type UserRole,
} from './api';

export type DemoRole = 'demo_resident' | 'demo_coordinator' | 'demo_administrator';

export interface DemoSessionMetadata {
  visitorId: string;
  expiresAt: string;
  backendMode: string;
  aiMode: string;
  actionsUsed: number;
  actionsQuota: number;
}

interface AuthContextValue {
  user: AuthUser | null;
  isHydrating: boolean;
  isDemoMode: boolean;
  isServerDemoSession: boolean;
  demoMeta: DemoSessionMetadata | null;
  demoRole: DemoRole;
  activeRole: UserRole | null;
  enterDemo: (role: DemoRole, resetVisitor?: boolean) => Promise<DemoSessionResponse>;
  exitDemo: () => void;
  setDemoRole: (role: DemoRole) => void;
  login: (
    email: string,
    password: string,
    totpCode?: string,
    recoveryCode?: string,
  ) => Promise<AuthUser>;
  register: (email: string, password: string, fullName: string) => Promise<RegisterResponse>;
  refreshUser: () => Promise<AuthUser | null>;
  logout: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | null>(null);
const DEMO_MODE_KEY = 'rescuemesh-demo-mode';
const DEMO_ROLE_KEY = 'rescuemesh-demo-role';
const DEMO_META_KEY = 'rescuemesh-demo-meta';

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

export function isCoordinatorRole(role: UserRole | null | undefined): boolean {
  return (
    role === 'coordinator' ||
    role === 'demo_coordinator' ||
    role === 'administrator' ||
    role === 'demo_administrator'
  );
}

export function isAdminRole(role: UserRole | null | undefined): boolean {
  return role === 'administrator' || role === 'demo_administrator';
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient();
  const [user, setUser] = useState<AuthUser | null>(null);
  const [isHydrating, setIsHydrating] = useState(true);
  const [isDemoMode, setIsDemoMode] = useState<boolean>(() => {
    if (typeof window === 'undefined') return false;
    return window.sessionStorage.getItem(DEMO_MODE_KEY) === 'true';
  });
  const [demoMeta, setDemoMeta] = useState<DemoSessionMetadata | null>(() => {
    if (typeof window === 'undefined') return null;
    try {
      const raw = window.sessionStorage.getItem(DEMO_META_KEY);
      return raw ? (JSON.parse(raw) as DemoSessionMetadata) : null;
    } catch {
      return null;
    }
  });
  const [demoRole, setDemoRoleState] = useState<DemoRole>(() => {
    if (typeof window === 'undefined') return 'demo_coordinator';
    const saved = window.sessionStorage.getItem(DEMO_ROLE_KEY);
    return saved === 'demo_resident' ||
      saved === 'demo_coordinator' ||
      saved === 'demo_administrator'
      ? saved
      : 'demo_coordinator';
  });

  const refreshUser = useCallback(async () => {
    try {
      const me = await apiClient.getMe();
      setUser(me);
      setIsDemoMode(false);
      if (typeof window !== 'undefined') {
        window.sessionStorage.removeItem(DEMO_MODE_KEY);
        if (!me.role.startsWith('demo_')) {
          window.sessionStorage.removeItem(DEMO_META_KEY);
          setDemoMeta(null);
        }
      }
      return me;
    } catch {
      setUser(null);
      return null;
    } finally {
      setIsHydrating(false);
    }
  }, []);

  useEffect(() => {
    void refreshUser();
  }, [refreshUser]);

  const setDemoRole = (role: DemoRole) => {
    setDemoRoleState(role);
    if (typeof window !== 'undefined') {
      window.sessionStorage.setItem(DEMO_ROLE_KEY, role);
    }
  };

  const enterDemo = async (
    role: DemoRole,
    resetVisitor = false,
  ): Promise<DemoSessionResponse> => {
    setDemoRole(role);
    const res = await apiClient.createDemoSession({
      role,
      reset_visitor: resetVisitor,
    });
    const meta: DemoSessionMetadata = {
      visitorId: res.visitor_id,
      expiresAt: res.expires_at,
      backendMode: res.backend_mode,
      aiMode: res.ai_mode,
      actionsUsed: res.actions_used,
      actionsQuota: res.actions_quota,
    };
    setCsrfToken(res.csrf_token);
    setUser(res.user);
    setDemoMeta(meta);
    setIsDemoMode(false);
    if (typeof window !== 'undefined') {
      window.sessionStorage.removeItem(DEMO_MODE_KEY);
      window.sessionStorage.setItem(DEMO_META_KEY, JSON.stringify(meta));
    }
    queryClient.clear();
    return res;
  };

  const exitDemo = () => {
    setIsDemoMode(false);
    setDemoMeta(null);
    if (typeof window !== 'undefined') {
      window.sessionStorage.removeItem(DEMO_MODE_KEY);
      window.sessionStorage.removeItem(DEMO_META_KEY);
    }
  };

  const login = async (
    email: string,
    password: string,
    totpCode?: string,
    recoveryCode?: string,
  ) => {
    const res = await apiClient.login({
      email,
      password,
      totp_code: totpCode,
      recovery_code: recoveryCode,
    });
    setCsrfToken(res.csrf_token);
    setUser(res.user);
    exitDemo();
    queryClient.clear();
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
      exitDemo();
      queryClient.clear();
    }
  };

  const isServerDemoSession = Boolean(user?.role.startsWith('demo_'));
  const activeRole: UserRole | null = user ? user.role : isDemoMode ? demoRole : null;

  return (
    <AuthContext.Provider
      value={{
        user,
        isHydrating,
        isDemoMode,
        isServerDemoSession,
        demoMeta,
        demoRole,
        activeRole,
        enterDemo,
        exitDemo,
        setDemoRole,
        login,
        register,
        refreshUser,
        logout,
      }}
    >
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
