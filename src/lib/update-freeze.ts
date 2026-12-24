let frozen = false;

export function isUpdateFrozen(): boolean {
	return frozen;
}

export function setUpdateFrozen(value: boolean): void {
	frozen = value;
}
