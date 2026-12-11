# Inbox de skills

Acá nacen las skills nuevas. **No se instalan**: el instalador del harness
copia `harness/skills/` y nada más, así que lo que está en el inbox no llega a
ninguna máquina.

## Cómo se usa

1. La skill nueva se escribe en `harness/inbox/<id>/`, con su `SKILL.md` y, si
   hace falta, `scripts/`, `references/` o `assets/`.
2. Se revisa a mano: el estándar está en `harness/skills/README.md`.
3. Si entra, se mueve a `harness/skills/<id>/` (común) o a
   `harness/agents/<tecnología>/skills/<id>/` (de una sola tecnología).
4. Si no entra, se borra.

## Por qué existe

Las skills del harness son estándar de la casa: se cambian a mano y con el
conocimiento de quién decide. Una skill que crea un agente nace en el inbox,
se lee y se promueve. Las skills de un proyecto van en `.agents/skills/` del
propio proyecto, nunca en el harness.

## Reglas

- El inbox no se instala ni se publica como skill.
- El hook de git (`check_skill`) **no** revisa el inbox: ahí pueden vivir
  borradores.
- Al promover una skill, tiene que cumplir el formato: `check_skill
  harness/skills` sale con código 0.
