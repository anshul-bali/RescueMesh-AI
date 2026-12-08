import type { ReactNode } from 'react';
import { Link, useLocation, useNavigate } from 'react-router-dom';
import { Activity, Cpu, FlaskConical, Home, LayoutDashboard, LogOut, Map, Radar, Settings2 } from 'lucide-react';
import { isAdminRole, isCoordinatorRole, useAuth } from '../../lib/auth';
import type { UserRole } from '../../lib/api';

interface NavItem {
  to: string;
  label: string;
  icon: ReactNode;
  visibleFor: (role: UserRole | null) => boolean;
}

const WORKSPACE_LINKS: NavItem[] = [
  {
    to: '/coordinator',
    label: 'Command Centre',
    icon: <LayoutDashboard className="w-4 h-4" aria-hidden="true" />,
    visibleFor: (r) => isCoordinatorRole(r),
  },
  {
    to: '/map',
    label: 'Disaster Map',
    icon: <Map className="w-4 h-4" aria-hidden="true" />,
    visibleFor: () => true,
  },
  {
    to: '/ai-operations',
    label: 'AI Operations',
    icon: <Cpu className="w-4 h-4" aria-hidden="true" />,
    visibleFor: (r) => isCoordinatorRole(r),
  },
  {
    to: '/resident',
    label: 'Resident Portal',
    icon: <Home className="w-4 h-4" aria-hidden="true" />,
    visibleFor: () => true,
  },
  {
    to: '/admin',
    label: 'Admin Console',
    icon: <Settings2 className="w-4 h-4" aria-hidden="true" />,
    visibleFor: (r) => isAdminRole(r),
  },
  {
    to: '/status',
    label: 'System Status',
    icon: <Activity className="w-4 h-4" aria-hidden="true" />,
    visibleFor: () => true,
  },
  {
    to: '/demo',
    label: 'Explore Demo',
    icon: <FlaskConical className="w-4 h-4" aria-hidden="true" />,
    visibleFor: (r) => Boolean(r?.startsWith('demo_')),
  },
];

interface AppSidebarProps {
  footerCard: ReactNode;
}

export function AppSidebar({ footerCard }: AppSidebarProps) {
  const { pathname } = useLocation();
  const { activeRole, user, logout } = useAuth();
  const navigate = useNavigate();

  const visibleLinks = WORKSPACE_LINKS.filter((item) => item.visibleFor(activeRole));

  return (
    <aside className="w-full lg:w-64 shrink-0 bg-light-surface-container-low dark:bg-dark-surface-container-low border-b lg:border-b-0 lg:border-r border-light-outline-variant dark:border-dark-outline-variant p-gutter-md flex flex-col justify-between gap-gutter-lg lg:min-h-screen">
      <div className="flex flex-col gap-gutter-lg">
        <Link to="/" className="flex items-center gap-gutter-sm px-2 py-1">
          <span className="w-8 h-8 rounded bg-deep-navy dark:bg-teal flex items-center justify-center text-pure-white">
            <Radar className="w-4 h-4" aria-hidden="true" />
          </span>
          <span className="font-headline text-title-lg text-light-on-surface dark:text-dark-on-surface">
            RescueMesh AI
          </span>
        </Link>

        <nav aria-label="Workspace navigation" className="flex flex-col gap-1">
          {visibleLinks.map((item) => {
            const active = pathname === item.to;
            return (
              <Link
                key={item.to}
                to={item.to}
                aria-current={active ? 'page' : undefined}
                className={
                  active
                    ? 'flex items-center gap-gutter-sm px-3 py-2.5 rounded bg-teal-tint dark:bg-dark-primary-container text-light-primary dark:text-dark-on-primary-container font-semibold text-label-lg'
                    : 'flex items-center gap-gutter-sm px-3 py-2.5 rounded text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container dark:hover:bg-dark-surface-container text-label-lg transition-colors duration-state-change'
                }
              >
                {item.icon}
                <span>{item.label}</span>
              </Link>
            );
          })}
        </nav>
      </div>

      <div className="flex flex-col gap-gutter-sm">
        {footerCard}
        {user ? (
          <button
            type="button"
            onClick={() => {
              navigate('/auth', { replace: true });
              void logout();
            }}
            className="flex items-center justify-center gap-2 px-3 py-2 rounded border border-light-outline-variant dark:border-dark-outline-variant text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant hover:bg-light-surface-container dark:hover:bg-dark-surface-container"
          >
            <LogOut className="w-3.5 h-3.5" aria-hidden="true" />
            <span>Sign Out</span>
          </button>
        ) : null}
      </div>
    </aside>
  );
}
