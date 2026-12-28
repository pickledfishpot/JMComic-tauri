/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_ENABLE_POC?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
