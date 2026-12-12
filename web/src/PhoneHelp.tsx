export default function PhoneHelp() {
  return (
    <details className="rounded-xl border border-white/10 bg-white/5 text-sm text-slate-200">
      <summary className="cursor-pointer rounded-xl p-4 font-semibold text-emerald-300 focus-visible:outline-2 focus-visible:outline-emerald-300">
        Come usare la dashboard dal telefono
      </summary>
      <div className="space-y-3 px-4 pb-4 leading-relaxed">
        <h2 className="font-semibold text-white">
          1. Mantieni attivo Tailscale
        </h2>
        <p>
          Su iPhone o Android, apri Tailscale e attiva la connessione. Verifica
          che risulti connesso e lascialo attivo anche quando cambi app.
        </p>
        <h2 className="font-semibold text-white">
          2. Aggiungi alla schermata Home
        </h2>
        <p>
          Apri questa pagina nel browser del telefono usando lo stesso indirizzo
          privato.
        </p>
        <ul className="list-disc space-y-3 pl-5">
          <li>
            <strong>iPhone con Safari</strong> — Tocca Condividi (il quadrato
            con la freccia verso l’alto), poi Aggiungi alla schermata Home e
            Aggiungi.
          </li>
          <li>
            <strong>Android con Chrome</strong> — Tocca il menu con i tre
            puntini in alto a destra, scegli Aggiungi a schermata Home e
            conferma.
          </li>
        </ul>
        <h2 className="font-semibold text-white">La pagina non si apre?</h2>
        <p>
          Controlla la connessione a Internet e verifica che Tailscale sia
          connesso. Ricarica la pagina. Se il problema continua, verifica che il
          computer della dashboard sia acceso e collegato a Tailscale.
        </p>
      </div>
    </details>
  );
}
