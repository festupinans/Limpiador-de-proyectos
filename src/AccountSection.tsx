import { useEffect, useRef, useState } from "react";
import { cancelLogIn, logIn, logOut, toError, type Account, type AppError } from "./api";
import { ErrorText } from "./ErrorText";
import type { Texts } from "./i18n";

interface Props {
  account: Account | null;
  t: Texts;
  onAccount: (account: Account | null) => void;
}

export function AccountSection({ account, t, onAccount }: Props) {
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const active = useRef(false);

  // Cerrar Ajustes abandona un inicio de sesión a medias.
  useEffect(
    () => () => {
      if (active.current) void cancelLogIn();
    },
    [],
  );

  const run = async (work: () => Promise<Account | null>) => {
    setError(null);
    try {
      onAccount(await work());
    } catch (e) {
      const failure = toError(e);
      if (failure.code !== "loginCancelled") setError(failure);
    }
  };

  const start = async () => {
    active.current = true;
    setWaiting(true);
    await run(logIn);
    active.current = false;
    setWaiting(false);
  };

  return (
    <section className="account">
      <h3>{t.account}</h3>
      {account ? (
        <div className="row">
          <span>
            {account.name}
            <span className="path">{account.email}</span>
          </span>
          <button onClick={() => run(() => logOut().then(() => null))}>{t.logOut}</button>
        </div>
      ) : waiting ? (
        <div className="row">
          <span role="status">{t.loggingIn}</span>
          <button onClick={() => cancelLogIn()}>{t.cancel}</button>
        </div>
      ) : (
        <>
          <button onClick={start}>{t.logIn}</button>
          <p className="muted">{t.accountHint}</p>
        </>
      )}
      {error && (
        <p className="error" role="alert">
          <ErrorText error={error} t={t} />
        </p>
      )}
    </section>
  );
}
