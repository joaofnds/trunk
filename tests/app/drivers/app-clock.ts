export interface AppClock {
	elapseUntil<T>(description: string, condition: () => T | null): Promise<T>;
	settled(): Promise<void>;
}
