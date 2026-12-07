import { Link } from 'react-router-dom';

export function PublicFooter() {
  return (
    <footer className="bg-light-surface-container-low dark:bg-dark-surface-container-low border-t border-light-outline-variant dark:border-dark-outline-variant">
      <div className="max-w-7xl mx-auto px-gutter-md md:px-gutter-lg py-gutter-lg flex flex-col sm:flex-row items-center justify-between gap-gutter-md">
        <p className="text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
          RescueMesh AI — Continuous Disaster Intelligence &amp; Response Coordination
        </p>
        <div className="flex items-center gap-gutter-lg text-label-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
          <a href="#ai-architecture" className="hover:text-light-primary dark:hover:text-dark-primary">
            Capabilities
          </a>
          <a href="#security" className="hover:text-light-primary dark:hover:text-dark-primary">
            Security &amp; Privacy
          </a>
          <Link to="/status" className="hover:text-light-primary dark:hover:text-dark-primary">
            API Docs
          </Link>
          <Link to="/status" className="hover:text-light-primary dark:hover:text-dark-primary">
            System Status
          </Link>
        </div>
      </div>
    </footer>
  );
}
