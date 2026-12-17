import { toast } from "@/components/ui/toast-stack";
import { chamar, dentroDoApp } from "./ponte";

const chave = "ditase.ultimaLembranca";
const dia = 86_400_000;

export function lembrarAtualizacao() {
  if (!dentroDoApp()) return;
  function conferir() {
    if (document.hidden || !document.hasFocus()) return;
    try {
      const agora = Date.now();
      const anterior = Number(localStorage.getItem(chave));
      if (anterior > 0 && anterior <= agora && agora - anterior < 90 * dia) return;
      localStorage.setItem(chave, String(agora));
      if (anterior > 0 && anterior <= agora) {
        toast("Lembrete de atualização", {
          description: "Você pode procurar atualizações do Dita.se em Ajustes.",
          duration: 10000,
          action: { label: "Abrir Ajustes", onClick: () => { location.hash = "#/ajustes"; } },
        });
      }
    } catch {
      // Sem armazenamento local, evite repetir o aviso em toda abertura.
    }
  }
  conferir();
  window.addEventListener("focus", conferir);
  const timer = window.setInterval(conferir, dia);
  return () => {
    window.removeEventListener("focus", conferir);
    window.clearInterval(timer);
  };
}

export async function procurarAtualizacao() {
  if (!dentroDoApp()) return "Abra o Dita.se instalado para procurar atualizações.";
  const mensagem = await chamar<string>("atualizacao.procurar");
  try {
    localStorage.setItem(chave, String(Date.now()));
  } catch {
    // A consulta funciona mesmo se o armazenamento do lembrete estiver indisponível.
  }
  return mensagem;
}
