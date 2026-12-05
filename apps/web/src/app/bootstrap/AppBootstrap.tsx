import { FeedbackDialogs } from "../feedback/FeedbackDialogs";
import type { QueryClient } from "@tanstack/react-query";
import { ObservabilityProvider } from "../providers/ObservabilityProvider";
import { AppRouter, AppRouterProvider } from "../router/AppRouter";
import { AppRouterRuntimeGate } from "../router/AppRouterRuntimeGate";
import { AppRuntimeProvider } from "../providers/AppRuntimeProvider";
import { CaptureDraftProvider } from "../providers/CaptureDraftProvider";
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
}

export const AppBootstrap = ({ platform, queryClient }: AppBootstrapProps) => (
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
                        <AppRouterRuntimeGate feedbackDialogs={<FeedbackDialogs />}>
                          <AppRouterProvider>
                            <AppRuntimeProvider>
                              <AppSpaceOperationalSurfaces>
                                <ShellProvider>
                                  <RouteFocusProvider>
                                    <AppRouter />
                                    <SpaceDocumentInstallAnnouncer />
                                  </RouteFocusProvider>
                                </ShellProvider>
                              </AppSpaceOperationalSurfaces>
                            </AppRuntimeProvider>
                          </AppRouterProvider>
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
