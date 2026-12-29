export interface DlpEngine {
  loadConfig(configText: string): void;
  obfuscate(input: Uint8Array | string): Uint8Array;
  deobfuscate(input: Uint8Array | string): Uint8Array;
  free(): void;
}

export interface DlpLoadOptions {
  allowUrl?: boolean;
  expectedBytes?: BufferSource;
}

export interface DlpLogicModule {
  load(source: BufferSource | string, options?: DlpLoadOptions): Promise<DlpEngine>;
}

export declare const DlpLogic: DlpLogicModule;
