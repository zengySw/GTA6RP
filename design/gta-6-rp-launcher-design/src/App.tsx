import type { JSX } from "react";
import { LauncherUpdateBanner, OfflineBanner } from "./components/Banners";
import { Modals } from "./components/modals";
import { PlayDock } from "./components/PlayDock";
import { Toasts } from "./components/Toasts";
import { TopBar } from "./components/TopBar";
import { AboutPage } from "./pages/About";
import { AuthPage } from "./pages/auth/AuthPage";
import { DiagnosticsPage } from "./pages/Diagnostics";
import { DownloadsPage } from "./pages/Downloads";
import { HomePage } from "./pages/Home";
import { NewsPage } from "./pages/News";
import { ProfilePage } from "./pages/Profile";
import { RulesPage } from "./pages/Rules";
import { ServersPage } from "./pages/Servers";
import { SettingsPage } from "./pages/Settings";
import { SupportPage } from "./pages/Support";
import { LauncherProvider, useLauncher } from "./state";
import type { Page } from "./types";

const PAGES: Record<Page, () => JSX.Element> = {
  home: HomePage,
  servers: ServersPage,
  news: NewsPage,
  downloads: DownloadsPage,
  profile: ProfilePage,
  settings: SettingsPage,
  diagnostics: DiagnosticsPage,
  about: AboutPage,
  rules: RulesPage,
  support: SupportPage,
};

function Launcher() {
  const { page, signedIn, offline, launcherUpdate } = useLauncher();
  const Current = PAGES[page];
  return (
    <div className="relative flex h-full flex-col bg-night-950">
      <TopBar />
      {offline && <OfflineBanner />}
      {launcherUpdate && !offline && signedIn && <LauncherUpdateBanner />}
      {signedIn ? (
        <>
          <main key={page} className="relative min-h-0 flex-1 animate-enter bg-night-900">
            <Current />
          </main>
          <PlayDock />
        </>
      ) : (
        <main className="relative min-h-0 flex-1">
          <AuthPage />
        </main>
      )}
      <Modals />
      <Toasts />
    </div>
  );
}

export default function App() {
  return (
    <LauncherProvider>
      <Launcher />
    </LauncherProvider>
  );
}
