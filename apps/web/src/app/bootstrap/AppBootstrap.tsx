import { FeedbackDialogs } from "../feedback/FeedbackDialogs";
import type { QueryClient } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { ObservabilityProvider } from "../providers/ObservabilityProvider";
import { AppRouter, AppRouterProvider } from "../router/AppRouter";
import { AppRouterRuntimeGate, type RuntimeGateViews } from "../router/AppRouterRuntimeGate";
import { AppRuntimeProvider } from "../providers/AppRuntimeProvider";
import { CaptureDraftProvider } from "../../ui/CaptureDraft";
import { LiveAnnouncerProvider } from "../../ui/LiveAnnouncer";
import { ErrorSlipProvider } from "../../ui/error-slip";
import { PlatformProvider, type PlatformProviderProps } from "../providers/PlatformProvider";
import { RouteFocusProvider } from "../providers/RouteFocusProvider";
import { RootErrorBoundary } from "./RootErrorBoundary";
import { RuntimeStatusProvider } from "../providers/RuntimeStatusProvider";
import { RuntimeGatedAccountStatusProvider } from "../providers/RuntimeGatedAccountStatusProvider";
import { ShellProvider } from "../providers/ShellProvider";
import { SpaceDocumentInstallAnnouncer } from "../providers/SpaceDocumentInstallAnnouncer";
import { AppSpaceOperationalSurfaces } from "../providers/AppSpaceOperationalSurfaces";
import { LegalNoticeProvider } from "../legal/LegalNoticeProvider";
import { BlossomLayer } from "../shell/blossom/BlossomCover";
import { FacetsQueryProvider } from "../providers/query";

interface AppBootstrapProps {
  platform?: Omit<PlatformProviderProps, "children">;
  queryClient?: QueryClient;
  shell?: ReactNode;
  gateViews?: Partial<RuntimeGateViews>;
}

const DesktopShell = () => (
  <AppRouterProvider>
    <RouteFocusProvider>
      <AppRouter />
    </RouteFocusProvider>
  </AppRouterProvider>
);

export const AppBootstrap = ({ platform, queryClient, shell = <DesktopShell />, gateViews }: AppBootstrapProps) => (
  <PlatformProvider {...platform}>
    <FacetsQueryProvider client={queryClient}>
      <LegalNoticeProvider>
        <ObservabilityProvider>
          <RootErrorBoundary>
            <RuntimeStatusProvider>
              <BlossomLayer>
                <CaptureDraftProvider>
                  <RuntimeGatedAccountStatusProvider>
                    <LiveAnnouncerProvider>
                      <ErrorSlipProvider>
                        <AppRouterRuntimeGate feedbackDialogs={<FeedbackDialogs />} views={gateViews}>
                          <AppRuntimeProvider>
                            <AppSpaceOperationalSurfaces>
                              <ShellProvider>
                                {shell}
                                <SpaceDocumentInstallAnnouncer />
                              </ShellProvider>
                            </AppSpaceOperationalSurfaces>
                          </AppRuntimeProvider>
                        </AppRouterRuntimeGate>
                      </ErrorSlipProvider>
                    </LiveAnnouncerProvider>
                  </RuntimeGatedAccountStatusProvider>
                </CaptureDraftProvider>
              </BlossomLayer>
            </RuntimeStatusProvider>
          </RootErrorBoundary>
        </ObservabilityProvider>
      </LegalNoticeProvider>
    </FacetsQueryProvider>
  </PlatformProvider>
);
