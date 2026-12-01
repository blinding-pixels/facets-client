import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import { createFacetsQueryClient } from "./queryClient";

interface FacetsQueryProviderProps {
  children: ReactNode;
  client?: QueryClient;
}

export const FacetsQueryProvider = ({ children, client }: FacetsQueryProviderProps) => {
  const [queryClient] = useState(() => client ?? createFacetsQueryClient());

  return <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>;
};
