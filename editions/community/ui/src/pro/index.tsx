// Community edition: Pro features (build with a prompt, Fix with AI, n8n import) are not included.
export const PRO = false;

export function Composer(_props: {
  mode: "create" | "edit";
  busy: boolean;
  aiReady: boolean;
  onSubmit: (prompt: string) => void;
  onSetupAi: () => void;
  onManual?: () => void;
}) {
  return null;
}

export function ImportModal(_props: { onImport: (json: unknown) => Promise<void>; onClose: () => void }) {
  return null;
}
