import type { MatchedAppRoute } from "./routes";

export const describeRoute = (route: MatchedAppRoute): string => {
  switch (route.kind) {
    case "root-redirect":
    case "home":
      return "Home";
    case "spaces":
      return "Spaces";
    case "space-redirect":
    case "space-overview":
      return "Space";
    case "space-projects":
      return "Space Projects";
    case "project":
      return "Project";
    case "not-found":
      return "Not found";
  }
};
