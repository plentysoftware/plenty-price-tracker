"""Sample things to watch, as the app keeps them (the prices are made up). Used by screens_seed.sh."""
import json, time, uuid
now = int(time.time() * 1000); day = 86400000
def link(shop, host, pts, **kw):
    h = [[now - int(d * day), p] for d, p in pts]
    d = dict(id=uuid.uuid4().hex, url=f"https://www.{host}/products/sample", shop=shop, price=h[-1][1] if h else None, was=None, inStock=True, currency="AUD", manual=False, history=h, checked=now, problem="", fails=0)
    d.update(kw); return d
def thing(name, links, **kw):
    d = dict(id=str(uuid.uuid4()), name=name, links=links, alerts=dict(below=None, sale=True, any=True, lowest=True, stock=False), archived="", created=now - 40 * day, updated=now, rev=0, dirty=True)
    d.update(kw); return d
JB, HN, GG = ("JB Hi-Fi", "jbhifi.com.au"), ("Harvey Norman", "harveynorman.com.au"), ("The Good Guys", "thegoodguys.com.au")
print(json.dumps([
    thing("Laptop", [link(*JB, [(35, 1449), (18, 1399), (1, 1299)], was=1449), link(*HN, [(35, 1379), (12, 1349)]), link(*GG, [(35, 1499), (8, 1399)], was=1499)], alerts=dict(below=1250, sale=True, any=True, lowest=True, stock=False)),
    thing("Headphones", [link(*GG, [(20, 399)], was=449), link(*JB, [(20, 429)])]),
    thing("Coffee machine", [link(*HN, [(30, 619), (1, 649)]), link(*GG, [(30, 699)])]),
    thing("Dishwasher", [link(*GG, [(30, 899)]), link(*HN, [(30, 949)])], alerts=dict(below=800, sale=False, any=False, lowest=True, stock=False)),
    thing("Robot vacuum", [link(*JB, [], problem="blocked", fails=3)]),
    thing("Air fryer", [link(*HN, [(60, 199), (26, 139)])], archived="bought", archivedAt=now - 25 * day, paid=139, paidShop="Harvey Norman"),
    thing("Vacuum", [link(*GG, [(60, 499)])], archived="stopped", archivedAt=now - 50 * day),
]))
