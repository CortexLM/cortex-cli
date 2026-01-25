import { createStore } from "solid-js/store";

export interface Attachment {
  id: string;
  name: string;
  type: "image" | "pdf" | "text" | "other";
  mimeType: string;
  size: number;
  dataUrl?: string; // For images
  content?: string; // For text files
  file?: File;
}

interface AttachmentsState {
  attachments: Attachment[];
  sessionId: string | null;
  isUploading: boolean;
  error: string | null;
}

const [state, setState] = createStore<AttachmentsState>({
  attachments: [],
  sessionId: null,
  isUploading: false,
  error: null,
});

function setSessionId(sessionId: string | null): void {
  if (sessionId !== state.sessionId) {
    setState({ sessionId, attachments: [], error: null });
  }
}

function getFileType(mimeType: string): Attachment["type"] {
  if (mimeType.startsWith("image/")) return "image";
  if (mimeType === "application/pdf") return "pdf";
  if (mimeType.startsWith("text/") || mimeType === "application/json") return "text";
  return "other";
}

async function addFiles(files: FileList | File[]): Promise<void> {
  setState("isUploading", true);
  setState("error", null);

  const fileArray = Array.from(files);
  const maxSize = 5 * 1024 * 1024; // 5MB

  for (const file of fileArray) {
    if (file.size > maxSize) {
      setState("error", `File ${file.name} is too large (max 5MB)`);
      continue;
    }

    const type = getFileType(file.type);
    const attachment: Attachment = {
      id: crypto.randomUUID(),
      name: file.name,
      type,
      mimeType: file.type,
      size: file.size,
      file,
    };

    // Read content based on type
    if (type === "image") {
      const dataUrl = await readFileAsDataUrl(file);
      attachment.dataUrl = dataUrl;
    } else if (type === "text") {
      const content = await readFileAsText(file);
      attachment.content = content;
    }

    setState("attachments", (a) => [...a, attachment]);
  }

  setState("isUploading", false);
}

function readFileAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}

function readFileAsText(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = reject;
    reader.readAsText(file);
  });
}

function removeAttachment(id: string): void {
  setState("attachments", (a) => a.filter((att) => att.id !== id));
}

function clearAttachments(): void {
  setState("attachments", []);
  setState("error", null);
}

function getAttachmentsForSubmit(): Array<{ type: string; name: string; content: string }> {
  return state.attachments.map((att) => ({
    type: att.mimeType,
    name: att.name,
    content: att.dataUrl || att.content || "",
  }));
}

export const attachmentsStore = {
  get attachments() {
    return state.attachments;
  },
  get sessionId() {
    return state.sessionId;
  },
  get isUploading() {
    return state.isUploading;
  },
  get error() {
    return state.error;
  },
  get hasAttachments() {
    return state.attachments.length > 0;
  },
  get totalSize() {
    return state.attachments.reduce((sum, a) => sum + a.size, 0);
  },

  setSessionId,
  addFiles,
  removeAttachment,
  clearAttachments,
  getAttachmentsForSubmit,
};
