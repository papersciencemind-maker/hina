import { useState } from "react";
import { api, errorText, type Profile } from "../api";
import { line, t } from "../i18n";

type Step = "name" | "gender" | "birthday";

/** First-run questions (spec §2.3): name, gender, birthday → profile.md. */
export function Onboarding({
  lang,
  persona,
  onTyping,
  onDone,
}: {
  lang: string;
  persona: string;
  onTyping: () => void;
  onDone: (p: Profile) => void;
}) {
  const [step, setStep] = useState<Step>("name");
  const [name, setName] = useState("");
  const [gender, setGender] = useState("");
  const [birthday, setBirthday] = useState("");
  const [error, setError] = useState<string | null>(null);
  // Lines are picked once per step so they don't change on every keystroke.
  const [hello] = useState(() => line(lang, persona, "onboardHello"));
  const [askName] = useState(() => line(lang, persona, "askName"));
  const [askGender] = useState(() => line(lang, persona, "askGender"));

  const finish = async (bday: string) => {
    const g = gender;
    let address = name.trim();
    if (lang === "vi") {
      if (g === t("vi", "onboard.male")) address = `anh ${address}`;
      else if (g === t("vi", "onboard.female")) address = `chị ${address}`;
    }
    try {
      const p = await api.saveProfile({ name: name.trim(), gender: g, birthday: bday, address });
      onDone(p);
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <div>
      {step === "name" && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (name.trim()) setStep("gender");
          }}
        >
          <div>{hello}</div>
          <div style={{ margin: "4px 0" }}>{askName}</div>
          <input
            type="text"
            autoFocus
            value={name}
            maxLength={60}
            onChange={(e) => {
              setName(e.target.value);
              onTyping();
            }}
          />
          <div className="row">
            <button className="btn primary" type="submit" disabled={!name.trim()}>
              {t(lang, "onboard.next")}
            </button>
          </div>
        </form>
      )}
      {step === "gender" && (
        <div>
          <div>{askGender}</div>
          <div className="row">
            {["onboard.male", "onboard.female", "onboard.other", "onboard.skip"].map((k) => (
              <button
                key={k}
                className="btn"
                onClick={() => {
                  setGender(k === "onboard.skip" ? "" : t(lang, k));
                  setStep("birthday");
                }}
              >
                {t(lang, k)}
              </button>
            ))}
          </div>
        </div>
      )}
      {step === "birthday" && (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void finish(birthday);
          }}
        >
          <div>{line(lang, persona, "askBirthday", { user: name.trim() })}</div>
          <input type="date" value={birthday} onChange={(e) => setBirthday(e.target.value)} />
          <div className="row">
            <button className="btn primary" type="submit" disabled={!birthday}>
              {t(lang, "onboard.next")}
            </button>
            <button className="btn" type="button" onClick={() => void finish("")}>
              {t(lang, "onboard.skip")}
            </button>
          </div>
        </form>
      )}
      {error && <div className="meta">{t(lang, "common.error", { msg: error })}</div>}
    </div>
  );
}
