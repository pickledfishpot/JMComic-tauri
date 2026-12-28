export function errorMessage(reason: unknown): string {
  if (typeof reason === "object" && reason !== null && "message" in reason) {
    const message = Reflect.get(reason, "message");
    if (typeof message === "string") return message;
  }
  return reason instanceof Error ? reason.message : String(reason);
}
