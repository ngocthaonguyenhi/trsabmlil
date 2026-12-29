export type PluriaboardSessionHandle = Object;

export const createSession: () => PluriaboardSessionHandle;
export const dispatchJson: (session: PluriaboardSessionHandle, eventJson: string) => string | null;
export const dispatchBatchJson: (session: PluriaboardSessionHandle, eventsJson: string) => string | null;
export const activeLayoutJson: (session: PluriaboardSessionHandle) => string | null;
export const uiStateJson: (session: PluriaboardSessionHandle) => string | null;
