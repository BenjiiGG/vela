import { RotateCw } from "lucide-react";
import { toVelaError } from "@/services/api";
import { Button, Message } from "./ui";

export function DirectoryError({ error, onRetry }: { error: unknown; onRetry: () => void }) {
  const { code, message } = toVelaError(error);
  return (
    <Message
      title={
        code === "addon" ? "El addon no ha podido abrir esta carpeta" : "No se ha podido abrir"
      }
      actions={
        <Button nav="error:retry" tone="primary" icon={RotateCw} onClick={onRetry}>
          Reintentar
        </Button>
      }
    >
      {message}
    </Message>
  );
}
