import { getCurrentInstance, type App } from "vue";

// Window-local memory only. Destroying a panel does not end the app session.
export function windowSession<T>(
  create: () => T,
  dispose?: (session: T) => void,
) {
  const sessions = new WeakMap<App, T>();
  return () => {
    const app = getCurrentInstance()!.appContext.app;
    if (!sessions.has(app)) {
      const session = create();
      sessions.set(app, session);
      app.onUnmount(() => {
        dispose?.(session);
        sessions.delete(app);
      });
    }
    return sessions.get(app)!;
  };
}
