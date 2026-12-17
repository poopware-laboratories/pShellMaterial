"""The Calendar app's events: when they repeat and when to remind.

An event is {id, title, date "2026-12-13", time "14:30" or "" for all day, minutes, repeat, remind}.
`repeat` is "", day, week, month or year; `remind` is minutes before, or -1 for none."""
import calendar
import json
from datetime import date, datetime, timedelta

REPEATS = ("", "day", "week", "month", "year")


def clean(text):
    """The events in the saved text, without any that make no sense."""
    try:
        items = json.loads(text or "[]")
    except ValueError:
        return []
    good = []
    for e in items if isinstance(items, list) else []:
        try:
            date.fromisoformat(e["date"])
            if e.get("time"):
                datetime.strptime(e["time"], "%H:%M")
            if e.get("repeat", "") in REPEATS and isinstance(e["title"], str):
                good.append(e)
        except (KeyError, TypeError, ValueError):
            pass
    return good


def days(event, first, last):
    """Every day from first to last on which the event starts."""
    start, repeat = date.fromisoformat(event["date"]), event.get("repeat", "")
    if not repeat:
        return [start] if first <= start <= last else []
    if repeat in ("day", "week"):
        step = 1 if repeat == "day" else 7
        d = start + timedelta(max(0, -((start - first).days // step)) * step) if first > start else start
        out = []
        while d <= last:
            if d >= first:
                out.append(d)
            d += timedelta(step)
        return out
    out, (y, m) = [], (max(start, first).year, max(start, first).month)
    while (y, m) <= (last.year, last.month):
        if repeat == "month" or m == start.month:
            # The 31st, or 29 February: the last day of shorter months.
            d = date(y, m, min(start.day, calendar.monthrange(y, m)[1]))
            if d >= start and first <= d <= last:
                out.append(d)
        y, m = (y, m + 1) if m < 12 else (y + 1, 1)
    return out


def between(events, first, last):
    """Copies of the events with the day each falls on as `on`, in order."""
    out = [dict(e, on=d.isoformat()) for e in events for d in days(e, first, last)]
    return sorted(out, key=lambda e: (e["on"], e.get("time") or "", e["title"].casefold()))


def due(events, since, now):
    """(event, start) for reminders that fall after `since` and up to `now`. All-day events count from 9:00."""
    out = []
    for e in events:
        ahead = e.get("remind", -1)
        if not isinstance(ahead, int) or ahead < 0:
            continue
        early = timedelta(minutes=ahead)
        for d in days(e, (since + early).date(), (now + early).date()):
            start = datetime.combine(d, datetime.strptime(e.get("time") or "09:00", "%H:%M").time())
            if since < start - early <= now:
                out.append((e, start))
    return out
