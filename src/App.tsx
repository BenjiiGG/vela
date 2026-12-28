import { LazyMotion, MotionConfig, domMax, m } from "motion/react";
import { useAppearance } from "@/hooks/useAppearance";
import { useGamepad } from "@/hooks/useGamepad";
import { useKeyboard } from "@/hooks/useKeyboard";
import { useVelaEvents } from "@/hooks/useVelaEvents";
import { Shell } from "@/layouts/Shell";
import { AddonsPage } from "@/pages/AddonsPage";
import { BrowsePage } from "@/pages/BrowsePage";
import { HistoryPage, ListPage, SectionsPage } from "@/pages/CollectionPages";
import { DetailPage } from "@/pages/DetailPage";
import { HomePage } from "@/pages/HomePage";
import { SearchPage } from "@/pages/SearchPage";
import { SettingsPage } from "@/pages/SettingsPage";
import { useSettings } from "@/services/queries";
import { useVisit } from "@/stores/navigation";
import type { Route } from "@/types";

export function App() {
  const { data: settings } = useSettings();
  const { key, route } = useVisit();
  useAppearance(settings?.appearance);
  useVelaEvents();
  useKeyboard();
  useGamepad();
  return (
    <LazyMotion features={domMax} strict>
      <MotionConfig reducedMotion={settings?.appearance.reduceMotion ? "always" : "user"}>
        <Shell>
          <m.div
            key={key}
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            transition={{ duration: 0.16 }}
          >
            <Page route={route} />
          </m.div>
        </Shell>
      </MotionConfig>
    </LazyMotion>
  );
}

function Page({ route }: { route: Route }) {
  switch (route.name) {
    case "home":
      return <HomePage />;
    case "search":
      return <SearchPage />;
    case "movies":
    case "series":
      return <SectionsPage kind={route.name} />;
    case "list":
      return <ListPage />;
    case "history":
      return <HistoryPage />;
    case "addons":
      return <AddonsPage tab={route.tab} />;
    case "settings":
      return <SettingsPage section={route.section} />;
    case "browse":
      return <BrowsePage providerId={route.providerId} path={route.path} title={route.title} />;
    case "detail":
      return <DetailPage item={route.item} />;
  }
}
