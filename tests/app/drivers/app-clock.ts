/** The application's timers, as a driver waits on them. */
export interface AppClock {
	/** Waits for `condition`, firing the application's timers as they arm. */
	elapseUntil<T>(description: string, condition: () => T | null): Promise<T>;
	/** Waits until the application has nothing left to do. */
	settled(): Promise<void>;
}
