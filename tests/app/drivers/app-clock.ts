import type { NotYet } from "../harness/wait.js";

export interface AppClock {
	elapseUntil<T>(description: string, read: () => T | NotYet): Promise<T>;
	settled(): Promise<void>;
}
