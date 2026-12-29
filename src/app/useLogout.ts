import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import { logout, sessionKeys } from "../platform/session";

export function useLogout() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: logout,
    onSuccess: (session) => {
      queryClient.setQueryData(sessionKeys.current, session);
      navigate("/login", { replace: true });
    },
  });
}
