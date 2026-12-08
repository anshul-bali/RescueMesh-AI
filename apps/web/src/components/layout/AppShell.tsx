import type { ReactNode } from 'react';
import { DemoBanner } from './DemoBanner';
import { AppSidebar } from './AppSidebar';
import { AppHeader } from './AppHeader';

interface AppShellProps {
  bannerMessage: string;
  roleLabel: string;
  switchTo?: string;
  sidebarFooter: ReactNode;
  title: string;
  subtitle: string;
  headerControls?: ReactNode;
  showTimestamp?: boolean;
  children: ReactNode;
  noPaddingMain?: boolean;
}

export function AppShell({
  bannerMessage,
  roleLabel,
  switchTo,
  sidebarFooter,
  title,
  subtitle,
  headerControls,
  showTimestamp = true,
  children,
  noPaddingMain = false,
}: AppShellProps) {
  return (
    <div className="min-h-screen flex flex-col">
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:absolute focus:z-50 focus:top-2 focus:left-2 focus:px-3 focus:py-2 focus:rounded focus:bg-light-primary focus:text-pure-white text-label-lg"
      >
        Skip to main content
      </a>

      <DemoBanner message={bannerMessage} roleLabel={roleLabel} switchTo={switchTo} />

      <div className="flex-1 flex flex-col lg:flex-row">
        <AppSidebar footerCard={sidebarFooter} />

        <div className="flex-1 flex flex-col">
          <AppHeader
            title={title}
            subtitle={subtitle}
            rightControls={headerControls}
            showTimestamp={showTimestamp}
          />
          {noPaddingMain ? (
            <main id="main-content" tabIndex={-1} className="flex-1 flex flex-col">
              {children}
            </main>
          ) : (
            <main id="main-content" tabIndex={-1} className="p-gutter-lg flex flex-col gap-gutter-lg">
              {children}
            </main>
          )}
        </div>
      </div>
    </div>
  );
}
